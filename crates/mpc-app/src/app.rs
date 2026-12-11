use egui::{Align2, Color32, Event, FontId, Key, Rect, Stroke, StrokeKind, Ui};
use mpc_audio::{Controller, Output, Status};
use mpc_core::{Kit, PADS};

use crate::buttons::{self, Buttons, Press};
use crate::input::{LastPress, PadAction, Probe};
use crate::layout::{KEY_LABELS, pad_rects, split_probe};
use crate::session::Session;

const FLASH_SECONDS: f64 = 0.15;
const BG: Color32 = Color32::from_rgb(24, 24, 27);
const PAD: Color32 = Color32::from_rgb(58, 58, 64);
const PAD_LIT: Color32 = Color32::from_rgb(230, 80, 60);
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
    pub(crate) midi: crate::midi::Midi,
    #[cfg(test)]
    played: Vec<crate::input::PadHit>,
    #[cfg(test)]
    readout_fit: (f32, f32),
}

impl PadApp {
    pub fn new(kit: &Kit, session: Session, audio: Audio, show_probe: bool) -> Self {
        let pad_names = std::array::from_fn(|i| kit.sample_name(i).unwrap_or("").to_string());
        Self {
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
            midi: crate::midi::Midi::Off(""),
            #[cfg(test)]
            played: Vec::new(),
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

    pub fn show(&mut self, ui: &mut Ui) {
        let area = ui.max_rect();
        let base = (area.height() / 40.0).clamp(12.0, 22.0);
        let rows = if self.show_probe { PROBE_ROWS + 1 } else { 1 };
        let (probe_area, rest) = split_probe(area, rows as f32 * base * 1.35 + 12.0);
        let (bar_area, pad_area) = split_probe(rest, (area.height() / 14.0).clamp(36.0, 64.0));
        let bar_area = bar_area.shrink2(egui::vec2(8.0, 4.0));
        self.bar = buttons::row(bar_area, 6, 6.0);
        self.rects = pad_rects(
            pad_area.shrink(8.0),
            (pad_area.width().min(pad_area.height()) / 60.0).max(4.0),
        );

        let events = ui.input(|i| i.events.clone());
        let now = ui.input(|i| i.time);
        for press in self.buttons.handle(&events, &self.bar[..1]) {
            if press == Press::Down(0) {
                let _ = self.session.save();
            }
        }
        if events.iter().any(is_save_key) {
            let _ = self.session.save();
        }
        let hits = self.probe.handle(&events, &self.rects);
        let actions = self.probe.take_actions();
        if let Audio::Running { controller, .. } = &mut self.audio {
            for a in actions {
                match a {
                    PadAction::Hit { pad, velocity } => controller.hit(pad, velocity),
                    PadAction::Release { pad } => controller.release(pad),
                };
            }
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
            probe_lines(&self.probe, &self.audio, &self.kit_name)
        } else {
            vec![status_line(&self.probe, &self.audio, &self.kit_name)]
        };
        if self.show_probe {
            lines.push(self.midi.probe_line());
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

        let bar_font = FontId::proportional((bar_area.height() * 0.4).clamp(10.0, 22.0));
        let save = self.bar[0];
        painter.rect_filled(save, 6.0, PAD);
        painter.text(
            save.center(),
            Align2::CENTER_CENTER,
            "SAVE",
            bar_font.clone(),
            TEXT,
        );
        let mut note = self.session.message.clone();
        if let Some(m) = &self.missing {
            note = format!("{note}  ·  {m}");
        }
        let note_rect = Rect::from_min_max(self.bar[1].left_top(), bar_area.right_bottom());
        painter.with_clip_rect(note_rect).text(
            note_rect.left_center() + egui::vec2(4.0, 0.0),
            Align2::LEFT_CENTER,
            note,
            bar_font,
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
        if self.lit_until.iter().any(|&t| t > now) {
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

/// `ctrl+s` as in term-mpc (also cmd+s on macOS).
fn is_save_key(e: &Event) -> bool {
    matches!(e, Event::Key { key: Key::S, pressed: true, repeat: false, modifiers, .. }
        if modifiers.ctrl || modifiers.command)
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
        Event, Modifiers, PointerButton, RawInput, TouchDeviceId, TouchId, TouchPhase, pos2, vec2,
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
        let save = app.bar[0].center();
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
}
