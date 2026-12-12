use egui::{Align2, Color32, FontId, Rect, Stroke, StrokeKind, Ui};
use mpc_audio::{Command, Controller, Output, Status, Transport};
use mpc_core::{Kit, PADS};

use crate::buttons::{self, Buttons, Press};
use crate::input::{LastPress, Probe};
use crate::layout::{KEY_LABELS, pad_rects, split_probe};
use crate::session::Session;
use crate::touch::{self, Touch};
use crate::transport::{self, BAR, Control, Deck};

const FLASH_SECONDS: f64 = 0.15;
const BG: Color32 = Color32::from_rgb(24, 24, 27);
const PAD: Color32 = Color32::from_rgb(58, 58, 64);
const PAD_LIT: Color32 = Color32::from_rgb(230, 80, 60);
const BUTTON_ON: Color32 = Color32::from_rgb(120, 120, 132);
const TEXT: Color32 = Color32::from_rgb(235, 235, 235);
const DIM: Color32 = Color32::from_rgb(150, 150, 155);
const PROBE_ROWS: usize = 8;
const NOTE_CHARS: usize = 72;

pub enum Audio {
    Running {
        controller: Controller,
        output: Box<Output>,
    },
    Failed(String),
    /// No device: the engine is pulled by hand, for tests of the whole app.
    #[cfg(test)]
    Null {
        controller: Controller,
        backend: Box<mpc_audio::NullBackend>,
    },
}

impl Audio {
    pub(crate) fn controller(&self) -> Option<&Controller> {
        match self {
            Audio::Running { controller, .. } => Some(controller),
            #[cfg(test)]
            Audio::Null { controller, .. } => Some(controller),
            Audio::Failed(_) => None,
        }
    }

    pub(crate) fn controller_mut(&mut self) -> Option<&mut Controller> {
        match self {
            Audio::Running { controller, .. } => Some(controller),
            #[cfg(test)]
            Audio::Null { controller, .. } => Some(controller),
            Audio::Failed(_) => None,
        }
    }
}

pub struct PadApp {
    kit: Kit,
    deck: Deck,
    banner: Rect,
    kit_name: String,
    session: Session,
    missing: Option<String>,
    buttons: Buttons,
    bar: Vec<Rect>,
    pad_names: [String; PADS],
    probe: Probe,
    audio: Audio,
    show_probe: bool,
    rects: [Rect; PADS],
    lit_until: [f64; PADS],
    touch: Touch,
    live: crate::live::Live,
    pub(crate) sampling: Option<crate::capture::Sampling>,
    pub(crate) midi: crate::midi::Midi,
    #[cfg(test)]
    played: Vec<crate::input::PadHit>,
    #[cfg(test)]
    sent: Vec<Command>,
    /// Drawn text: what, width, room, font size.
    #[cfg(test)]
    fit: Vec<(String, f32, f32, f32)>,
    #[cfg(test)]
    readout_fit: (f32, f32),
}

impl PadApp {
    pub fn new(kit: &Kit, session: Session, audio: Audio, show_probe: bool) -> Self {
        let pad_names = std::array::from_fn(|i| kit.sample_name(i).unwrap_or("").to_string());
        Self {
            kit: kit.clone(),
            deck: Deck::default(),
            banner: Rect::NOTHING,
            kit_name: kit.name.clone(),
            missing: Session::missing_note(kit),
            live: crate::live::Live::new(kit, &session.project),
            sampling: None,
            session,
            buttons: Buttons::default(),
            bar: Vec::new(),
            pad_names,
            probe: Probe::with_touch(if show_probe {
                mpc_core::expression::TouchVelocity::Pressure
            } else {
                mpc_core::expression::TouchVelocity::Position
            }),
            audio,
            show_probe,
            rects: [Rect::NOTHING; PADS],
            lit_until: [0.0; PADS],
            touch: Touch::new(touch::Options {
                mode: touch::Mode::Window,
                ..Default::default()
            }),
            midi: crate::midi::Midi::Off(""),
            #[cfg(test)]
            played: Vec::new(),
            #[cfg(test)]
            sent: Vec::new(),
            #[cfg(test)]
            fit: Vec::new(),
            #[cfg(test)]
            readout_fit: (0.0, 0.0),
        }
    }

    pub fn with_touch(mut self, options: touch::Options) -> Self {
        self.touch = Touch::new(options);
        self
    }

    #[cfg(test)]
    pub fn probe(&self) -> &Probe {
        &self.probe
    }

    #[cfg(test)]
    pub fn pad_rects(&self) -> &[Rect; PADS] {
        &self.rects
    }

    fn transport(&self) -> Option<Transport> {
        self.audio.controller().map(|c| c.status().transport())
    }

    fn send(&mut self, cmds: Vec<Command>) {
        if let Some(controller) = self.audio.controller_mut() {
            for c in cmds {
                if !controller.send(c) {
                    self.session.message = "audio is busy: a control was dropped".into();
                }
            }
        } else {
            #[cfg(test)]
            self.sent.extend(cmds);
        }
    }

    pub fn show(&mut self, ui: &mut Ui) {
        let area = ui.max_rect();
        let base = (area.height() / 40.0).clamp(12.0, 22.0);
        let rows = if self.show_probe {
            PROBE_ROWS + touch::READOUT_ROWS + 2
        } else {
            1
        };
        let (probe_area, rest) = split_probe(area, rows as f32 * base * 1.35 + 12.0);
        let (banner, rest) = split_probe(rest, (area.height() / 18.0).clamp(28.0, 52.0));
        let bar_h = (area.height() / 14.0).clamp(36.0, 64.0);
        let bar_rows = bar_rows(area.width() - 16.0);
        let bar_h = if bar_rows > 1 {
            (bar_h * 0.8 * bar_rows as f32).max(34.0 * bar_rows as f32)
        } else {
            bar_h
        };
        let (bar_area, rest) = split_probe(rest, bar_h);
        let (note_area, pad_area) = split_probe(rest, base * 1.5);
        self.banner = banner.shrink2(egui::vec2(8.0, 2.0));
        let bar_area = bar_area.shrink2(egui::vec2(8.0, 4.0));
        self.bar = bar_rects(bar_area);
        self.rects = pad_rects(
            pad_area.shrink(8.0),
            (pad_area.width().min(pad_area.height()) / 60.0).max(4.0),
        );

        let events = ui.input(|i| i.events.clone());
        let now = ui.input(|i| i.time);
        if let Some(controller) = self.audio.controller_mut() {
            let (deck, session) = (&mut self.deck, &mut self.session);
            controller.drain(|r| deck.recorded(r, session));
        }
        let fresh = self.deck.refresh(&self.session, false);
        self.send(fresh);
        if let Some(sampling) = self.sampling.as_mut() {
            for note in sampling.collect(&mut self.session, &mut self.kit) {
                self.session.message = note;
            }
        }
        let changed = self.live.changes(&self.kit, &self.session.project);
        if changed.iter().any(|c| matches!(c, Command::Kit(_))) {
            self.pad_names =
                std::array::from_fn(|i| self.kit.sample_name(i).unwrap_or("").to_string());
        }
        self.send(changed);
        let audio_on = self.transport().is_some();
        let mut controls: Vec<(Control, bool)> = self
            .buttons
            .handle(&events, &self.bar)
            .into_iter()
            .map(|p| match p {
                Press::Down(i) => (BAR[i].0, true),
                Press::Up(i) => (BAR[i].0, false),
            })
            .collect();
        controls.extend(transport::key_controls(&events));
        for (c, pressed) in controls {
            let t = self.transport().unwrap_or_default();
            let offset = self
                .audio
                .controller()
                .map_or(0, |c| c.status().rec_offset());
            let cmds = self
                .deck
                .control(c, pressed, now, &t, &mut self.session, &self.kit, offset);
            if !audio_on
                && pressed
                && matches!(
                    c,
                    Control::PlayStop | Control::Play | Control::Continue | Control::Record
                )
            {
                self.session.message = "no audio device: nothing can play or record".into();
            }
            self.send(cmds);
        }
        self.probe.expr.tick(now);
        let view = ui.input(touch::View::read);
        let direct = self.touch.frame(
            ui.ctx(),
            view,
            std::time::Instant::now(),
            &events,
            &self.rects,
            &mut self.probe,
        );
        let mut hits = self.probe.handle(&events, &self.rects);
        let mut actions = self.probe.take_actions();
        hits.extend(direct.hits);
        actions.extend(direct.actions);
        let t = self.transport().unwrap_or_default();
        for a in actions {
            let cmds = self.deck.pad(a, &t, &mut self.session);
            self.send(cmds);
        }
        if let Some(controller) = self.audio.controller_mut() {
            controller.collect_trash();
        }
        for h in &hits {
            self.lit_until[h.pad] = now + FLASH_SECONDS;
        }
        if let Some(pad) = self.midi.new_hit() {
            self.lit_until[pad] = now + FLASH_SECONDS;
        }
        #[cfg(test)]
        self.played.extend(hits);

        let painter = ui.painter();
        painter.rect_filled(area, 0.0, BG);
        let mut lines = if self.show_probe {
            let mut lines = probe_lines(&self.probe, &self.audio, &self.kit_name);
            lines.extend(self.touch.readout(&self.probe));
            lines
        } else {
            let mut line = status_line(&self.probe, &self.audio, &self.kit_name);
            if self.session.read_only {
                line = format!("read-only  |  {line}");
            }
            vec![line]
        };
        if self.show_probe {
            lines.push(self.midi.probe_line());
            lines.push(self.probe.expr.readout());
        }
        let avail = probe_area.width() - 20.0;
        let widest = |size: f32| {
            lines
                .iter()
                .map(|l| {
                    painter
                        .layout_no_wrap(l.clone(), FontId::monospace(size), TEXT)
                        .size()
                        .x
                })
                .fold(0.0f32, f32::max)
        };
        let line = (base * (avail / widest(base)).min(1.0)).max(6.0);
        let font = FontId::monospace(line);
        #[cfg(test)]
        {
            self.readout_fit = (widest(line), avail);
        }
        for (i, text) in lines.iter().enumerate() {
            let pos = probe_area.min + egui::vec2(10.0, 6.0 + i as f32 * line * 1.35);
            let color = if i == 0 { TEXT } else { DIM };
            painter.text(pos, Align2::LEFT_TOP, text, font.clone(), color);
        }

        let t = self.transport();
        let (text, fill) = transport::banner(t.as_ref());
        let banner = self.banner;
        painter.rect_filled(banner, 6.0, fill);
        let position = t.map(|t| transport::position(&t, &self.session.project));
        let width = |text: &str, size: f32| {
            painter
                .layout_no_wrap(text.to_string(), FontId::proportional(size), TEXT)
                .size()
                .x
        };
        let big = (banner.height() * 0.5).clamp(11.0, 26.0);
        let avail = banner.width() - 20.0;
        let one_line = width(text, big) + position.as_deref().map_or(0.0, |p| width(p, big) + 24.0);
        let lines: Vec<(&str, Align2, egui::Pos2, f32)> = if one_line <= avail || position.is_none()
        {
            let size = big * (avail / one_line).min(1.0);
            let mut v = vec![(
                text,
                Align2::LEFT_CENTER,
                banner.left_center() + egui::vec2(10.0, 0.0),
                size,
            )];
            if let Some(p) = position.as_deref() {
                v.push((
                    p,
                    Align2::RIGHT_CENTER,
                    banner.right_center() - egui::vec2(10.0, 0.0),
                    size,
                ));
            }
            v
        } else {
            let half = (banner.height() * 0.4).clamp(9.0, 22.0);
            let p = position.as_deref().unwrap_or("");
            let size = half * (avail / width(text, half).max(width(p, half))).min(1.0);
            vec![
                (
                    text,
                    Align2::LEFT_BOTTOM,
                    banner.left_center() + egui::vec2(10.0, 0.0),
                    size,
                ),
                (
                    p,
                    Align2::LEFT_TOP,
                    banner.left_center() + egui::vec2(10.0, 1.0),
                    size,
                ),
            ]
        };
        #[cfg(test)]
        self.fit.clear();
        for (text, align, pos, size) in lines {
            #[cfg(test)]
            self.fit
                .push((text.to_string(), width(text, size), avail, size));
            painter.text(pos, align, text, FontId::proportional(size), Color32::WHITE);
        }

        let p = &self.session.project;
        let label_of = |c: Control, name: &'static str, on: bool| match c {
            Control::PlayStop if on => "PLAYING",
            Control::Metronome => match p.metronome {
                mpc_core::project::Metronome::Off => "METRO",
                mpc_core::project::Metronome::On => "METRO ON",
                mpc_core::project::Metronome::Record => "METRO REC",
            },
            Control::Save if on => "SAVE *",
            _ => name,
        };
        let cell = self.bar.iter().map(|r| r.width()).fold(f32::MAX, f32::min) - 6.0;
        let top = (self.bar[0].height() * 0.45).clamp(10.0, 18.0);
        let widest = ["PLAYING", "METRO REC", "SAVE *"]
            .into_iter()
            .chain(BAR.iter().map(|b| b.1))
            .map(|l| width(l, top))
            .fold(0.0f32, f32::max);
        let bar_size = (top * (cell / widest).min(1.0)).max(6.0);
        let bar_font = FontId::proportional(bar_size);
        #[cfg(test)]
        self.fit
            .push(("bar".into(), widest * bar_size / top, cell, bar_size));
        let p = &self.session.project;
        for (r, (c, name)) in self.bar.iter().zip(BAR) {
            let on = match c {
                Control::PlayStop => t.is_some_and(|t| t.playing),
                Control::Record => t.is_some_and(|t| t.armed || t.recording || t.count_in),
                Control::Erase => self.deck.erase_held(),
                Control::Metronome => p.metronome != mpc_core::project::Metronome::Off,
                Control::CountIn => p.count_in,
                Control::Save => self.session.dirty,
                _ => false,
            };
            let label = label_of(c, name, on);
            let fill = match c {
                Control::Record if on => Color32::from_rgb(200, 30, 40),
                Control::PlayStop if on => Color32::from_rgb(40, 120, 70),
                _ if on => BUTTON_ON,
                _ => PAD,
            };
            painter.rect_filled(*r, 6.0, fill);
            painter.with_clip_rect(*r).text(
                r.center(),
                Align2::CENTER_CENTER,
                label,
                bar_font.clone(),
                TEXT,
            );
        }
        let mut note = self.session.message.clone();
        if let Some(st) = self.audio.controller().map(|c| c.status()) {
            let lost = st.not_recorded() + st.lost_events();
            if lost > 0 {
                note = format!("{lost} hits not recorded (sequence full)  ·  {note}");
            }
            if st.warp_misses() > 0 {
                note = format!("{} warped hits silent  ·  {note}", st.warp_misses());
            }
        }
        if let Some(m) = &self.missing {
            note = format!("{note}  ·  {m}");
        }
        painter.with_clip_rect(note_area).text(
            note_area.left_center() + egui::vec2(10.0, 0.0),
            Align2::LEFT_CENTER,
            note,
            FontId::proportional(base * 0.9),
            DIM,
        );

        let label = FontId::proportional((self.rects[0].height() / 6.0).clamp(10.0, 28.0));
        let small = FontId::proportional((self.rects[0].height() / 9.0).clamp(8.0, 18.0));
        for (i, r) in self.rects.iter().enumerate() {
            let lit = self.lit_until[i] > now;
            painter.rect_filled(*r, 8.0, if lit { PAD_LIT } else { PAD });
            painter.rect_stroke(*r, 8.0, Stroke::new(1.0, DIM), StrokeKind::Inside);
            painter.text(
                r.left_top() + egui::vec2(8.0, 6.0),
                Align2::LEFT_TOP,
                format!("{}", i + 1),
                label.clone(),
                TEXT,
            );
            painter.text(
                r.right_top() + egui::vec2(-8.0, 6.0),
                Align2::RIGHT_TOP,
                KEY_LABELS[i],
                small.clone(),
                DIM,
            );
            painter.text(
                r.center_bottom() - egui::vec2(0.0, 8.0),
                Align2::CENTER_BOTTOM,
                &self.pad_names[i],
                small.clone(),
                DIM,
            );
        }
        for (id, pos) in self.probe.active_positions() {
            painter.circle_stroke(pos, line * 1.5, Stroke::new(2.0, TEXT));
            painter.text(
                pos + egui::vec2(0.0, -line * 2.0),
                Align2::CENTER_BOTTOM,
                format!("#{id}"),
                font.clone(),
                TEXT,
            );
        }
        for (_, pos, calibrated) in self.touch.markers() {
            let color = if calibrated { PAD_LIT } else { DIM };
            painter.circle_stroke(pos, line * 2.2, Stroke::new(2.0, color));
        }

        let ctx = ui.ctx();
        if self.lit_until.iter().any(|&t| t > now) || t.is_some_and(|t| t.playing) {
            ctx.request_repaint_after(std::time::Duration::from_millis(16));
        } else {
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
        }
    }
}

impl eframe::App for PadApp {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.show(ui);
    }
}

/// Rows of buttons: as few as keep each button wide enough to press and label.
fn bar_rows(width: f32) -> usize {
    (1..=3)
        .find(|&rows| width / BAR.len().div_ceil(rows) as f32 >= 60.0)
        .unwrap_or(3)
}

fn bar_rects(area: Rect) -> Vec<Rect> {
    let rows = bar_rows(area.width());
    let per = BAR.len().div_ceil(rows);
    let h = area.height() / rows as f32;
    let mut out = Vec::new();
    for row in 0..rows {
        let n = per.min(BAR.len() - out.len());
        let top = area.top() + row as f32 * h;
        let r = Rect::from_min_max(
            egui::pos2(area.left(), top),
            egui::pos2(area.right(), top + h),
        );
        out.extend(buttons::row(r.shrink2(egui::vec2(0.0, 2.0)), n, 4.0));
    }
    out
}

fn describe(p: &LastPress) -> String {
    let id = p.touch_id.map_or("-".into(), |id| format!("#{id}"));
    let pos = p
        .pos
        .map_or("-".into(), |p| format!("{:.0},{:.0}", p.x, p.y));
    let pad = p.pad.map_or("miss".into(), |p| format!("{}", p + 1));
    let vel = p.velocity.map_or("-".into(), |v| v.to_string());
    format!(
        "{:<5} id {id:<5} at {pos:<9} pad {pad:<4} vel {vel}",
        p.source.label()
    )
}

fn audio_lines(audio: &Audio) -> [String; 3] {
    match audio {
        Audio::Running { output, controller } => {
            let info = &output.info;
            let s: &Status = controller.status();
            let actual = info.buffer_frames.map_or("?".into(), |b| b.to_string());
            [
                format!("AUDIO   {} / {}", info.host, info.device),
                format!(
                    "STREAM  {} Hz {}ch {} buffer {actual} (asked {}) cb {} voices {} err {}",
                    info.sample_rate,
                    info.channels,
                    info.format,
                    info.requested_buffer,
                    s.last_callback_frames(),
                    s.active_voices(),
                    s.stream_errors()
                ),
                note(info.fallback.as_deref().unwrap_or("-")),
            ]
        }
        Audio::Failed(e) => ["AUDIO   off".into(), "STREAM  none".into(), note(e)],
        #[cfg(test)]
        Audio::Null { .. } => ["AUDIO   null".into(), "STREAM  none".into(), note("-")],
    }
}

fn note(text: &str) -> String {
    let mut s: String = text.chars().take(NOTE_CHARS).collect();
    if text.chars().count() > NOTE_CHARS {
        s.push_str("...");
    }
    format!("NOTE    {s}")
}

pub fn probe_lines(probe: &Probe, audio: &Audio, kit: &str) -> Vec<String> {
    let last_touch = probe
        .last_touch
        .as_ref()
        .map_or("none yet".into(), describe);
    let last = probe.last.as_ref().map_or("none yet".into(), describe);
    let mut lines = vec![
        format!(
            "TOUCHES active {}   max together {}",
            probe.active_touches(),
            probe.max_simultaneous
        ),
        format!("LAST    {last}"),
        format!("TOUCH   {last_touch}"),
        format!(
            "COUNTS  touch {} mouse {} key {} hits {} touch-as-mouse {} cancel {}",
            probe.touch_starts,
            probe.mouse_presses,
            probe.key_presses,
            probe.hits,
            probe.pointer_ignored,
            probe.touch_cancels
        ),
    ];
    lines.extend(audio_lines(audio));
    lines.push(format!("KIT     {kit}"));
    lines
}

pub fn status_line(probe: &Probe, audio: &Audio, kit: &str) -> String {
    let audio = match audio {
        Audio::Running { output, controller } => {
            let info = &output.info;
            format!(
                "{} Hz, {} voices",
                info.sample_rate,
                controller.status().active_voices()
            )
        }
        Audio::Failed(e) => format!("audio off: {e}"),
        #[cfg(test)]
        Audio::Null { .. } => "null audio".into(),
    };
    format!(
        "{kit}  |  touches {} (max {})  |  {audio}",
        probe.active_touches(),
        probe.max_simultaneous
    )
}

#[cfg(test)]
#[path = "app_tests.rs"]
mod tests;
