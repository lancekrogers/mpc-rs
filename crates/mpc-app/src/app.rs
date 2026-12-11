use egui::{Align2, Color32, FontId, Rect, Stroke, StrokeKind, Ui};
use mpc_audio::{Command, Controller, Output, Status, Transport};
use mpc_core::{Kit, PADS};

use crate::buttons::{self, Buttons, Press};
use crate::input::{LastPress, Probe};
use crate::layout::{KEY_LABELS, pad_rects, split_probe};
use crate::session::Session;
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
    #[cfg(test)]
    played: Vec<crate::input::PadHit>,
    #[cfg(test)]
    sent: Vec<Command>,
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
            session,
            buttons: Buttons::default(),
            bar: Vec::new(),
            pad_names,
            probe: Probe::default(),
            audio,
            show_probe,
            rects: [Rect::NOTHING; PADS],
            lit_until: [0.0; PADS],
            #[cfg(test)]
            played: Vec::new(),
            #[cfg(test)]
            sent: Vec::new(),
            #[cfg(test)]
            readout_fit: (0.0, 0.0),
        }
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
        match &self.audio {
            Audio::Running { controller, .. } => Some(controller.status().transport()),
            Audio::Failed(_) => None,
        }
    }

    fn send(&mut self, cmds: Vec<Command>) {
        if let Audio::Running { controller, .. } = &mut self.audio {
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
        let rows = if self.show_probe { PROBE_ROWS } else { 1 };
        let (probe_area, rest) = split_probe(area, rows as f32 * base * 1.35 + 12.0);
        let (banner, rest) = split_probe(rest, (area.height() / 18.0).clamp(28.0, 52.0));
        let (bar_area, rest) = split_probe(rest, (area.height() / 14.0).clamp(36.0, 64.0));
        let (note_area, pad_area) = split_probe(rest, base * 1.5);
        self.banner = banner.shrink2(egui::vec2(8.0, 2.0));
        let bar_area = bar_area.shrink2(egui::vec2(8.0, 4.0));
        self.bar = buttons::row(bar_area, BAR.len(), 4.0);
        self.rects = pad_rects(
            pad_area.shrink(8.0),
            (pad_area.width().min(pad_area.height()) / 60.0).max(4.0),
        );

        let events = ui.input(|i| i.events.clone());
        let now = ui.input(|i| i.time);
        if let Audio::Running { controller, .. } = &mut self.audio {
            let (deck, session) = (&mut self.deck, &mut self.session);
            controller.drain(|r| deck.recorded(r, session));
        }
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
            let offset = match &self.audio {
                Audio::Running { controller, .. } => controller.status().rec_offset(),
                Audio::Failed(_) => 0,
            };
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
        let hits = self.probe.handle(&events, &self.rects);
        let t = self.transport().unwrap_or_default();
        for a in self.probe.take_actions() {
            let cmds = self.deck.pad(a, &t, &mut self.session);
            self.send(cmds);
        }
        if let Audio::Running { controller, .. } = &mut self.audio {
            controller.collect_trash();
        }
        for h in &hits {
            self.lit_until[h.pad] = now + FLASH_SECONDS;
        }
        #[cfg(test)]
        self.played.extend(hits);

        let painter = ui.painter();
        painter.rect_filled(area, 0.0, BG);
        let lines = if self.show_probe {
            probe_lines(&self.probe, &self.audio, &self.kit_name)
        } else {
            vec![status_line(&self.probe, &self.audio, &self.kit_name)]
        };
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
        painter.rect_filled(self.banner, 6.0, fill);
        let banner_font = FontId::proportional((self.banner.height() * 0.5).clamp(11.0, 26.0));
        painter.text(
            self.banner.left_center() + egui::vec2(10.0, 0.0),
            Align2::LEFT_CENTER,
            text,
            banner_font.clone(),
            Color32::WHITE,
        );
        if let Some(t) = &t {
            painter.text(
                self.banner.right_center() - egui::vec2(10.0, 0.0),
                Align2::RIGHT_CENTER,
                transport::position(t, &self.session.project),
                banner_font,
                Color32::WHITE,
            );
        }

        let bar_font = FontId::proportional((bar_area.height() * 0.3).clamp(8.0, 18.0));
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
            let label = match c {
                Control::PlayStop if on => "PLAYING",
                Control::Metronome => match p.metronome {
                    mpc_core::project::Metronome::Off => "METRO",
                    mpc_core::project::Metronome::On => "METRO ON",
                    mpc_core::project::Metronome::Record => "METRO REC",
                },
                Control::Save if on => "SAVE *",
                _ => name,
            };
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
    };
    format!(
        "{kit}  |  touches {} (max {})  |  {audio}",
        probe.active_touches(),
        probe.max_simultaneous
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{
        Event, Key, Modifiers, PointerButton, RawInput, TouchDeviceId, TouchId, TouchPhase, pos2,
        vec2,
    };

    fn app() -> PadApp {
        let (session, kit) = Session::bundled().unwrap();
        PadApp::new(&kit, session, Audio::Failed("test".into()), true)
    }

    fn raw(events: Vec<Event>) -> RawInput {
        RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 800.0))),
            events,
            ..RawInput::default()
        }
    }

    fn frame(ctx: &egui::Context, app: &mut PadApp, events: Vec<Event>) {
        ctx.run_ui(raw(events), |ui| app.show(ui))
            .drop_without_applying_deltas();
    }

    fn touch(id: u64, phase: TouchPhase, pos: egui::Pos2) -> Event {
        Event::Touch {
            device_id: TouchDeviceId(3),
            id: TouchId(id),
            phase,
            pos,
            force: None,
        }
    }

    #[test]
    fn two_fingers_through_a_real_context_play_two_pads() {
        let ctx = egui::Context::default();
        let mut app = app();
        frame(&ctx, &mut app, vec![]);
        let rects = *app.pad_rects();
        assert!(rects.iter().all(|r| r.width() > 50.0));
        let a = rects[0].center();
        let b = rects[13].center();
        let events = vec![
            touch(1, TouchPhase::Start, a),
            Event::PointerMoved(a),
            Event::PointerButton {
                pos: a,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::NONE,
            },
            touch(2, TouchPhase::Start, b),
        ];
        frame(&ctx, &mut app, events);
        let pads: Vec<_> = app.played.iter().map(|h| h.pad).collect();
        assert_eq!(pads, vec![0, 13]);
        assert_eq!(app.probe().max_simultaneous, 2);
        assert_eq!(app.probe().pointer_ignored, 1);
        let lines = probe_lines(app.probe(), &app.audio, "k");
        assert!(
            lines[0].contains("active 2") && lines[0].contains("max together 2"),
            "{}",
            lines[0]
        );
        assert!(
            lines[2].contains("#2") && lines[2].contains("pad 14"),
            "{}",
            lines[2]
        );
        assert_eq!(lines.len(), PROBE_ROWS);
        assert_eq!(lines[4], "AUDIO   off");
        assert_eq!(lines[6], "NOTE    test");
    }

    #[test]
    fn velocity_follows_where_the_finger_lands() {
        let ctx = egui::Context::default();
        let mut app = app();
        frame(&ctx, &mut app, vec![]);
        let r = app.pad_rects()[5];
        let top = pos2(r.center().x, r.top() + 1.0);
        let bottom = pos2(r.center().x, r.bottom() - 1.0);
        let events = vec![
            touch(1, TouchPhase::Start, top),
            touch(2, TouchPhase::Start, bottom),
        ];
        frame(&ctx, &mut app, events);
        assert!(app.played[0].velocity > 120, "{:?}", app.played);
        assert!(app.played[1].velocity < 8, "{:?}", app.played);
    }

    #[test]
    fn the_readout_fits_the_window_with_large_counters_and_a_long_error() {
        for size in [vec2(900.0, 700.0), vec2(960.0, 600.0), vec2(640.0, 400.0)] {
            let ctx = egui::Context::default();
            let long = "x".repeat(300);
            let (session, kit) = Session::bundled().unwrap();
            let mut app = PadApp::new(&kit, session, Audio::Failed(long), true);
            app.probe.touch_starts = 1_234_567;
            app.probe.mouse_presses = 1_234_567;
            app.probe.key_presses = 1_234_567;
            app.probe.hits = 12_345_678;
            app.probe.pointer_ignored = 1_234_567;
            app.probe.touch_cancels = 1_234_567;
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), size)),
                ..RawInput::default()
            };
            ctx.run_ui(input, |ui| app.show(ui))
                .drop_without_applying_deltas();
            let (widest, avail) = app.readout_fit;
            assert!(
                widest > 0.0 && widest <= avail + 0.5,
                "{size:?}: {widest} > {avail}"
            );
        }
    }

    #[test]
    fn the_save_button_and_ctrl_s_save_without_playing_a_pad() {
        let ctx = egui::Context::default();
        let mut app = app();
        frame(&ctx, &mut app, vec![]);
        assert!(app.session.message.starts_with("bundled kit"));
        let i = BAR.iter().position(|(c, _)| *c == Control::Save).unwrap();
        let save = app.bar[i].center();
        frame(&ctx, &mut app, vec![touch(1, TouchPhase::Start, save)]);
        assert!(
            app.session.message.starts_with("not saved"),
            "{}",
            app.session.message
        );
        app.session.message.clear();
        let ctrl_s = Event::Key {
            key: egui::Key::S,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::CTRL,
        };
        frame(
            &ctx,
            &mut app,
            vec![touch(1, TouchPhase::End, save), ctrl_s],
        );
        assert!(app.session.message.starts_with("not saved"));
        assert!(app.played.is_empty(), "{:?}", app.played);
    }

    #[test]
    fn transport_buttons_and_keys_send_commands_and_play_no_pad() {
        let ctx = egui::Context::default();
        let mut app = app();
        frame(&ctx, &mut app, vec![]);
        let at = |c: Control| app.bar[BAR.iter().position(|(b, _)| *b == c).unwrap()].center();
        let (rec, metro, tempo) = (
            at(Control::Record),
            at(Control::Metronome),
            at(Control::TempoUp),
        );
        let bpm = app.session.project.bpm;
        frame(
            &ctx,
            &mut app,
            vec![
                touch(1, TouchPhase::Start, rec),
                touch(1, TouchPhase::End, rec),
            ],
        );
        assert!(
            app.session.message.contains("no audio"),
            "{}",
            app.session.message
        );
        frame(
            &ctx,
            &mut app,
            vec![
                touch(2, TouchPhase::Start, metro),
                touch(2, TouchPhase::End, metro),
            ],
        );
        let click = |pos, pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        frame(
            &ctx,
            &mut app,
            vec![Event::PointerMoved(tempo), click(tempo, true)],
        );
        frame(&ctx, &mut app, vec![click(tempo, false)]);
        let key = |key, modifiers| Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        };
        frame(
            &ctx,
            &mut app,
            vec![
                key(Key::Space, Modifiers::NONE),
                key(Key::R, Modifiers::CTRL),
                key(Key::Z, Modifiers::SHIFT),
                Event::Text("T".into()),
            ],
        );
        let kinds: Vec<String> = app
            .sent
            .iter()
            .map(|c| {
                format!("{c:?}")
                    .split([' ', '(', '{'])
                    .next()
                    .unwrap()
                    .to_string()
            })
            .collect();
        assert_eq!(
            kinds,
            [
                "Record",
                "Configure",
                "Warps",
                "Bpm",
                "Play",
                "Record",
                "Configure"
            ],
            "{kinds:?}"
        );
        assert_eq!(app.session.project.bpm, bpm + 1.0);
        assert!(app.played.is_empty(), "{:?}", app.played);
    }
}
