//! Touch read straight from the touchscreen, so the compositor cannot cancel a third finger.
//!
//! The window still gets the first touches; each window touch-down is paired with the device
//! touch-down nearest in time to learn the device-to-window map. Until that map is trusted the
//! window path plays the pads; after, the device path does and window touches only calibrate.

pub mod calib;
pub mod fit;
#[cfg(target_os = "linux")]
mod linux;
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub mod mt;

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::time::Instant;

use egui::{Event, Pos2, Rect, TouchPhase, Vec2, pos2};
use mpc_core::PADS;

use crate::expressive::{DIRECT_DEVICE, touch_key};
use crate::input::{LastPress, PadAction, PadHit, Probe, Source};
use crate::layout::pad_at;
use calib::{Calibrator, NEEDED};
use fit::{Point, guess};
use mt::{Contact, Phase};

pub const READOUT_ROWS: usize = 2;
const TEXT_CHARS: usize = 72;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    Window,
    Direct,
    #[default]
    Auto,
}

impl Mode {
    pub fn parse(s: &str) -> Result<Mode, String> {
        match s {
            "window" => Ok(Mode::Window),
            "direct" => Ok(Mode::Direct),
            "auto" => Ok(Mode::Auto),
            other => Err(format!(
                "--touch: expected window, direct or auto, not {other}"
            )),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Options {
    pub mode: Mode,
    pub device: Option<PathBuf>,
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
#[derive(Debug, Clone, PartialEq)]
pub struct DeviceInfo {
    pub name: String,
    pub path: String,
    pub slots: usize,
    /// Physical width over height of the panel in its own axes.
    pub aspect: f64,
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
#[derive(Debug)]
pub enum Msg {
    Opened(DeviceInfo),
    Frame {
        contacts: Vec<Contact>,
        seen: Instant,
    },
    Lost(String),
    Unavailable(String),
}

#[derive(Debug)]
enum Path {
    Starting,
    Window(String),
    Direct(DeviceInfo),
}

/// What the touch path needs to know about the window each frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    pub size: Vec2,
    pub ppp: f32,
    pub focused: bool,
    /// Window position on screen, where the platform reports it (never on Wayland).
    pub origin: Option<Pos2>,
}

impl View {
    pub fn read(i: &egui::InputState) -> View {
        View {
            size: i.viewport_rect().size(),
            ppp: i.pixels_per_point(),
            focused: i.focused,
            origin: i.viewport().inner_rect.map(|r| r.min),
        }
    }
}

#[derive(Debug, Default)]
pub struct Out {
    pub hits: Vec<PadHit>,
    pub actions: Vec<PadAction>,
}

#[derive(Debug)]
pub struct Touch {
    options: Options,
    started: bool,
    rx: Option<Receiver<Msg>>,
    path: Path,
    calib: Calibrator,
    direct_owns: bool,
    down: BTreeMap<u64, Point>,
    held: BTreeMap<u64, usize>,
    view: Option<View>,
    pub max_direct: usize,
    pub unfocused_ignored: u64,
    pub outside_ignored: u64,
}

impl Touch {
    pub fn new(options: Options) -> Touch {
        Touch {
            options,
            started: false,
            rx: None,
            path: Path::Starting,
            calib: Calibrator::default(),
            direct_owns: false,
            down: BTreeMap::new(),
            held: BTreeMap::new(),
            view: None,
            max_direct: 0,
            unfocused_ignored: 0,
            outside_ignored: 0,
        }
    }

    #[cfg(test)]
    pub fn with_source(rx: Receiver<Msg>) -> Touch {
        let mut t = Touch::new(Options::default());
        t.started = true;
        t.rx = Some(rx);
        t
    }

    fn start(&mut self, ctx: &egui::Context) {
        self.started = true;
        if self.options.mode == Mode::Window {
            self.path = Path::Window("--touch window".into());
            return;
        }
        #[cfg(target_os = "linux")]
        {
            self.rx = Some(linux::spawn(self.options.device.clone(), ctx.clone()));
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = ctx;
            self.unavailable("direct touch is only built for Linux".into());
        }
    }

    fn unavailable(&mut self, why: String) {
        if self.options.mode == Mode::Direct {
            eprintln!("touch: {why}; using window touch");
        }
        self.path = Path::Window(why);
    }

    fn drives(&self) -> bool {
        matches!(self.path, Path::Direct(_)) && self.calib.fitted().is_some()
    }

    /// The path that plays pads changes only when no finger is down on either path,
    /// so one touch can never be played by both.
    fn settle_owner(&mut self, probe: &Probe) {
        if self.down.is_empty() && probe.active_touches() == 0 {
            self.direct_owns = self.drives();
        }
    }

    fn release_held(&mut self, out: &mut Out) {
        for (_, pad) in std::mem::take(&mut self.held) {
            out.actions.push(PadAction::Release { pad });
        }
    }

    /// Runs before `Probe::handle` for the same frame, and tells it whether window touches play.
    pub fn frame(
        &mut self,
        ctx: &egui::Context,
        view: View,
        now: Instant,
        events: &[Event],
        rects: &[Rect; PADS],
        probe: &mut Probe,
    ) -> Out {
        let mut out = Out::default();
        if !self.started {
            self.start(ctx);
        }
        if let Some(prev) = self.view {
            if prev.size != view.size || prev.ppp != view.ppp {
                self.calib.invalidate("window resized");
            } else if prev.origin != view.origin {
                self.calib.invalidate("window moved");
            }
            if prev.focused && !view.focused {
                self.release_held(&mut out);
            }
        }
        self.view = Some(view);
        self.settle_owner(probe);

        let msgs: Vec<Msg> = self
            .rx
            .as_ref()
            .map_or(Vec::new(), |rx| rx.try_iter().collect());
        for msg in msgs {
            match msg {
                Msg::Opened(info) => self.path = Path::Direct(info),
                Msg::Unavailable(why) => self.unavailable(why),
                Msg::Lost(why) => {
                    self.release_held(&mut out);
                    self.down.clear();
                    self.calib.invalidate("touchscreen lost");
                    self.direct_owns = false;
                    self.path = Path::Window(format!("direct touch lost: {why}"));
                }
                Msg::Frame { contacts, seen } => {
                    for c in contacts {
                        self.contact(c, seen, view, rects, probe, &mut out);
                    }
                }
            }
        }

        for e in events {
            if let Event::Touch {
                phase: TouchPhase::Start,
                pos,
                ..
            } = e
            {
                self.calib
                    .window_down(now, [f64::from(pos.x), f64::from(pos.y)]);
            }
        }
        self.calib.settle(now);
        if self.held.is_empty() {
            probe.expr.release_device(DIRECT_DEVICE);
        }
        probe.direct_owns_touch = self.direct_owns;
        probe.max_simultaneous = probe.max_simultaneous.max(self.max_direct);
        out
    }

    fn contact(
        &mut self,
        c: Contact,
        seen: Instant,
        view: View,
        rects: &[Rect; PADS],
        probe: &mut Probe,
        out: &mut Out,
    ) {
        match c.phase {
            Phase::Down => {
                self.settle_owner(probe);
                self.down.insert(c.id, c.pos);
                self.max_direct = self.max_direct.max(self.down.len());
                self.calib.device_down(seen, c.pos);
                if !self.direct_owns {
                    return;
                }
                if !view.focused {
                    self.unfocused_ignored += 1;
                    return;
                }
                let Some(f) = self.calib.fitted() else { return };
                let [x, y] = f.map.apply(c.pos);
                let pos = pos2(x as f32, y as f32);
                if !Rect::from_min_size(Pos2::ZERO, view.size).contains(pos) {
                    self.outside_ignored += 1;
                    return;
                }
                let pad = pad_at(rects, pos);
                let key = touch_key(DIRECT_DEVICE, c.id);
                let velocity = pad.map(|p| {
                    probe
                        .expr
                        .down(key, p, rects[p], pos, c.force, c.area)
                        .velocity
                });
                if let (Some(pad), Some(velocity)) = (pad, velocity) {
                    self.held.insert(c.id, pad);
                    out.hits.push(PadHit {
                        pad,
                        velocity,
                        source: Source::Direct,
                    });
                    out.actions.push(PadAction::Hit { pad, velocity });
                    probe.hits += 1;
                }
                let press = LastPress {
                    source: Source::Direct,
                    touch_id: Some(c.id),
                    pos: Some(pos),
                    pad,
                    velocity,
                };
                probe.last = Some(press);
                probe.last_touch = Some(press);
            }
            Phase::Move => {
                if let Some(p) = self.down.get_mut(&c.id) {
                    *p = c.pos;
                }
                if self.held.contains_key(&c.id)
                    && let Some(f) = self.calib.fitted()
                {
                    let [x, y] = f.map.apply(c.pos);
                    let key = touch_key(DIRECT_DEVICE, c.id);
                    probe
                        .expr
                        .moved(key, pos2(x as f32, y as f32), c.force, c.area);
                }
            }
            Phase::Up => {
                self.down.remove(&c.id);
                probe.expr.up(touch_key(DIRECT_DEVICE, c.id));
                if let Some(pad) = self.held.remove(&c.id) {
                    out.actions.push(PadAction::Release { pad });
                }
            }
        }
    }

    /// Where the device sees fingers, in window points, and whether that is calibrated.
    pub fn markers(&self) -> Vec<(u64, Pos2, bool)> {
        let (Path::Direct(info), Some(view)) = (&self.path, self.view) else {
            return Vec::new();
        };
        let (map, calibrated) = match self.calib.fitted() {
            Some(f) => (f.map, true),
            None => (
                guess(f64::from(view.size.x), f64::from(view.size.y), info.aspect),
                false,
            ),
        };
        self.down
            .iter()
            .map(|(id, p)| {
                let [x, y] = map.apply(*p);
                (*id, pos2(x as f32, y as f32), calibrated)
            })
            .collect()
    }

    pub fn readout(&self, probe: &Probe) -> [String; READOUT_ROWS] {
        let cancels = probe.touch_cancels;
        match &self.path {
            Path::Starting => [
                "PATH    starting".into(),
                format!("CALIB   -   compositor cancels {cancels}"),
            ],
            Path::Window(why) => [
                clip("PATH    window  ", why),
                format!("CALIB   not needed   compositor cancels {cancels}"),
            ],
            Path::Direct(info) => {
                let owner = if self.direct_owns {
                    "device plays"
                } else {
                    "window plays"
                };
                let (calib, why) = match self.calib.fitted() {
                    Some(f) => {
                        let ppp = self.view.map_or(1.0, |v| f64::from(v.ppp));
                        let state =
                            format!("calibrated {:.1} px over {} pairs", f.rms * ppp, f.pairs);
                        (state, "")
                    }
                    None => (
                        format!("uncalibrated {}/{NEEDED}", self.calib.pair_count()),
                        self.calib
                            .dropped
                            .unwrap_or("tap pads one at a time, not in a line"),
                    ),
                };
                [
                    clip(
                        &format!(
                            "PATH    direct ({owner}) active {} max {} ",
                            self.down.len(),
                            self.max_direct
                        ),
                        &format!("{} {}", info.path, info.name),
                    ),
                    clip(
                        &format!(
                            "CALIB   {calib}  cancels {cancels}  ignored unfocused {} outside {}  ",
                            self.unfocused_ignored, self.outside_ignored
                        ),
                        why,
                    ),
                ]
            }
        }
    }
}

fn clip(head: &str, text: &str) -> String {
    let mut s: String = text.chars().take(TEXT_CHARS).collect();
    if text.chars().count() > TEXT_CHARS {
        s.push_str("...");
    }
    format!("{head}{s}")
}

#[cfg(test)]
mod tests;
