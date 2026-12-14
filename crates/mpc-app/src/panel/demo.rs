//! A stand-in model with plausible state, so the panel can be drawn and played with before
//! the engine is wired to it. It makes no sound.

use std::collections::BTreeMap;

use super::model::{
    DialLook, Display, Light, Line, Meters, PadLook, PanelAction, PanelModel, PanelView, Span, Tab,
    Tone, Transport, TransportState,
};
use super::table::{by_id, pad_binding};

const STEPS: usize = 32;
const COUNT_IN_BEATS: u8 = 4;
const FLASH: f64 = 0.18;
const COLS: usize = 48;
const ROWS: usize = 11;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Sample,
    Seq,
    PadFx,
    KnobFx,
}

impl Mode {
    fn title(self) -> &'static str {
        match self {
            Mode::Sample => "Sample Mode",
            Mode::Seq => "Sequence Mode",
            Mode::PadFx => "Pad FX",
            Mode::KnobFx => "Knob FX",
        }
    }
}

#[derive(Debug, Clone)]
pub struct DemoModel {
    names: [String; 16],
    pub mode: Mode,
    pub shift: bool,
    pub selected: usize,
    pub bank: u8,
    pub muted: [bool; 16],
    looped: [bool; 16],
    pub mute_mode: bool,
    note_repeat: bool,
    tabs: [bool; 3],
    pub transport: TransportState,
    started: f64,
    bpm: f64,
    pattern: Vec<(usize, usize)>,
    knobs: [f32; 3],
    main_volume: f32,
    pub fader: f32,
    flashed: [f64; 16],
    peak: (f32, f32),
    now: f64,
    pub status: String,
    pub quit: bool,
}

impl DemoModel {
    pub fn new(names: [String; 16]) -> Self {
        let pattern = vec![
            (0, 0),
            (8, 0),
            (4, 1),
            (12, 1),
            (16, 0),
            (22, 0),
            (20, 1),
            (28, 1),
        ]
        .into_iter()
        .chain((0..STEPS).step_by(2).map(|s| (s, 2)))
        .collect();
        Self {
            names,
            mode: Mode::Sample,
            shift: false,
            selected: 0,
            bank: 0,
            muted: [false; 16],
            looped: [false; 16],
            mute_mode: false,
            note_repeat: false,
            tabs: [true, false, false],
            transport: TransportState::Stopped,
            started: 0.0,
            bpm: 94.0,
            pattern,
            knobs: [0.0, 1.0, 0.25],
            main_volume: 0.8,
            fader: 0.7,
            flashed: [f64::NEG_INFINITY; 16],
            peak: (0.0, 0.0),
            now: 0.0,
            status: "demo panel: no engine, no sound".into(),
            quit: false,
        }
    }

    /// A demo with the names of the first sixteen sounds of a drum kit.
    pub fn with_drum_names() -> Self {
        let base = ["kick", "snare", "hihat", "clap", "tick"];
        Self::new(std::array::from_fn(|i| {
            base.get(i).map_or(String::new(), |s| (*s).to_string())
        }))
    }

    fn beats(&self) -> f64 {
        (self.now - self.started).max(0.0) * self.bpm / 60.0
    }

    fn step(&self) -> usize {
        match self.transport {
            TransportState::Playing | TransportState::Recording => {
                (self.beats() * 4.0) as usize % STEPS
            }
            _ => 0,
        }
    }

    fn position(&self) -> String {
        let (bar, beat, tick) = match self.transport {
            TransportState::Playing | TransportState::Recording => {
                let b = self.beats();
                (
                    (b / 4.0) as u32 % 2 + 1,
                    b as u32 % 4 + 1,
                    ((b.fract()) * 960.0) as u32,
                )
            }
            _ => (1, 1, 0),
        };
        format!("{bar:03}.{beat:02}.{tick:03}")
    }

    fn start(&mut self, state: TransportState) {
        self.transport = state;
        self.started = self.now;
    }

    fn play(&mut self) {
        match self.transport {
            TransportState::Stopped => self.start(TransportState::Playing),
            TransportState::Armed => self.start(TransportState::CountIn {
                beat: 1,
                of: COUNT_IN_BEATS,
            }),
            _ => {}
        }
    }

    fn press(&mut self, id: &'static str, shift: bool) {
        let label = by_id(id).map_or(id, |b| b.label);
        if id == "shift" {
            self.shift = !self.shift;
            return;
        }
        if shift && let Some(name) = by_id(id).and_then(|b| b.shift_label) {
            self.shift = false;
            self.status = format!("SHIFT+{label}: {name}");
            match id {
                "mute" => self.muted = [false; 16],
                "loop" => self.status = format!("REVERSE pad {}", self.selected + 1),
                "play" => self.play(),
                _ => {}
            }
            return;
        }
        self.status = label.to_string();
        match id {
            "sample" => self.mode = Mode::Sample,
            "seq" => self.mode = Mode::Seq,
            "padfx" => self.mode = Mode::PadFx,
            "knobfx" => self.mode = Mode::KnobFx,
            "mute" => self.mute_mode = !self.mute_mode,
            "loop" => self.looped[self.selected] = !self.looped[self.selected],
            "noterepeat" => self.note_repeat = !self.note_repeat,
            "padbank" => self.bank = (self.bank + 1) % 8,
            "b1" | "b2" | "b3" => {
                let i = usize::from(id.as_bytes()[1] - b'1');
                self.tabs = [false; 3];
                self.tabs[i] = true;
            }
            "seqrecord" => {
                self.transport = match self.transport {
                    TransportState::Stopped => TransportState::Armed,
                    TransportState::Armed => TransportState::Stopped,
                    TransportState::Playing => TransportState::Recording,
                    TransportState::Recording => TransportState::Playing,
                    s => s,
                };
            }
            "play" => self.play(),
            "playstop" => match self.transport {
                TransportState::Stopped | TransportState::Armed => self.play(),
                _ => self.transport = TransportState::Stopped,
            },
            "stop" => self.transport = TransportState::Stopped,
            "quit" => self.quit = true,
            "minus" => self.selected = (self.selected + 15) % 16,
            "plus" => self.selected = (self.selected + 1) % 16,
            _ => {}
        }
    }

    fn pad_down(&mut self, pad: usize, velocity: u8, shift: bool) {
        if shift {
            self.shift = false;
            self.status = format!(
                "SHIFT+PAD {}: {}",
                pad + 1,
                pad_binding(pad).shift_label.unwrap_or("")
            );
            return;
        }
        if self.mute_mode {
            self.muted[pad] = !self.muted[pad];
            return;
        }
        self.selected = pad;
        if self.muted[pad] {
            return;
        }
        self.flashed[pad] = self.now;
        let level = f32::from(velocity) / 127.0;
        self.peak = (self.peak.0.max(level), self.peak.1.max(level * 0.9));
        if self.transport == TransportState::Recording {
            self.pattern.push((self.step(), pad));
        }
        self.status = format!("pad {} {} vel {velocity}", pad + 1, self.names[pad]);
    }

    fn turn(&mut self, id: &str, steps: i32) {
        let d = steps as f32 * 0.01;
        match id {
            "k1" | "k2" | "k3" => {
                let i = usize::from(id.as_bytes()[1] - b'1');
                self.knobs[i] = (self.knobs[i] + d).clamp(0.0, 1.0);
            }
            "mainvolume" => self.main_volume = (self.main_volume + d).clamp(0.0, 1.0),
            "fader" => self.fader = (self.fader + d * 5.0).clamp(0.0, 1.0),
            "encoder" | "arrows" => {
                self.selected = (self.selected as i32 + steps).rem_euclid(16) as usize
            }
            _ => {}
        }
    }

    fn dead_ids(&self) -> &'static [&'static str] {
        match self.mode {
            Mode::Seq => &["chop", "loop", "16levels"],
            _ => &[],
        }
    }

    fn lights(&self) -> BTreeMap<&'static str, Light> {
        let mut l = BTreeMap::new();
        let mode = match self.mode {
            Mode::Sample => "sample",
            Mode::Seq => "seq",
            Mode::PadFx => "padfx",
            Mode::KnobFx => "knobfx",
        };
        l.insert(mode, Light::Lit);
        for (id, on) in [
            ("shift", self.shift),
            ("mute", self.mute_mode),
            ("noterepeat", self.note_repeat),
            ("loop", self.looped[self.selected]),
            (
                "seqrecord",
                matches!(
                    self.transport,
                    TransportState::Armed
                        | TransportState::CountIn { .. }
                        | TransportState::Recording
                ),
            ),
            (
                "play",
                matches!(
                    self.transport,
                    TransportState::Playing | TransportState::Recording
                ),
            ),
        ] {
            if on {
                l.insert(id, Light::Lit);
            }
        }
        for (i, on) in self.tabs.iter().enumerate() {
            if *on {
                l.insert(["b1", "b2", "b3"][i], Light::Lit);
            }
        }
        for id in self.dead_ids() {
            l.insert(id, Light::Dead);
        }
        l
    }

    fn knob_names(&self) -> [(&'static str, String); 3] {
        let k = self.knobs;
        match self.mode {
            Mode::Seq => [
                ("Length", format!("{} Bars", 1 + (k[0] * 7.0) as u32)),
                ("Q", "1/16".into()),
                ("RT Swing", format!("{}%", 50 + (k[2] * 25.0) as u32)),
            ],
            _ => [
                ("Start", format!("{:.3}", k[0])),
                ("End", format!("{:.3}", k[1])),
                ("Loop", format!("{:.3}", k[2])),
            ],
        }
    }

    fn screen(&self) -> Vec<Line> {
        let mut lines = Vec::new();
        let mut head = vec![Span::new(self.mode.title(), Tone::Yellow).bold()];
        if self.shift {
            let pad = COLS.saturating_sub(self.mode.title().len() + 7);
            head.push(Span::new(" ".repeat(pad), Tone::Text));
            head.push(Span::new(" SHIFT ", Tone::White).on(Tone::Red).bold());
        }
        lines.push(Line(head));
        match self.mode {
            Mode::Seq => self.seq_screen(&mut lines),
            Mode::Sample => self.sample_screen(&mut lines),
            Mode::PadFx | Mode::KnobFx => {
                lines.push(Line::plain(""));
                for (i, name) in ["Filter Sweep", "Stutter 1/8", "Tape Stop", "Bit Crush"]
                    .iter()
                    .enumerate()
                {
                    let sel = i == self.selected % 4;
                    let span = Span::new(
                        format!(" {:<2} {name:<20}", i + 1),
                        if sel { Tone::Black } else { Tone::Text },
                    );
                    lines.push(Line(vec![if sel { span.on(Tone::Cyan) } else { span }]));
                }
            }
        }
        let cells = self.knob_names();
        while lines.len() < ROWS - 1 {
            lines.push(Line::default());
        }
        let w = COLS / 3;
        let mut row = Vec::new();
        for (name, value) in &cells {
            let room = w.saturating_sub(name.len() + 2);
            row.push(Span::new(format!("{name} {value:>room$} "), Tone::Text));
        }
        lines.push(Line(row));
        lines
    }

    fn sample_screen(&self, lines: &mut Vec<Line>) {
        let p = self.selected;
        let mut flags = vec![
            Span::new(
                format!(
                    "{}{:02}  {:<12}",
                    (b'A' + self.bank) as char,
                    p + 1,
                    self.names[p]
                ),
                Tone::Text,
            )
            .bold(),
        ];
        for (name, on) in [
            ("NoteOn", false),
            ("Rev", false),
            ("Loop", self.looped[p]),
            ("16Lv", false),
        ] {
            flags.push(Span::new(
                format!(" {name} "),
                if on { Tone::Black } else { Tone::Dim },
            ));
            if on {
                let s = flags.pop().unwrap();
                flags.push(s.on(Tone::Green));
            }
        }
        lines.push(Line(flags));
        lines.push(Line::default());
        let rows = 6;
        let seed = p as f32 * 1.7 + 0.3;
        for r in 0..rows {
            let level = 1.0 - (r as f32 + 0.5) / rows as f32 * 2.0;
            let mut spans = Vec::new();
            for c in 0..COLS {
                let t = c as f32 / COLS as f32;
                let amp = (-(t * 5.0)).exp() * (0.55 + 0.45 * ((t * 40.0 + seed).sin()).abs());
                let filled = level.abs() <= amp;
                let marker = c == (self.knobs[0] * (COLS - 1) as f32) as usize
                    || c == (self.knobs[1] * (COLS - 1) as f32) as usize;
                let bg = if marker {
                    Some(Tone::Yellow)
                } else if filled {
                    Some(Tone::Cyan)
                } else {
                    None
                };
                spans.push(Span {
                    text: " ".into(),
                    fg: Tone::Text,
                    bg,
                    bold: false,
                });
            }
            lines.push(Line(spans));
        }
    }

    fn seq_screen(&self, lines: &mut Vec<Line>) {
        lines.push(Line(vec![
            Span::new("Seq A01  ", Tone::Text).bold(),
            Span::new("4/4  ", Tone::Dim),
            Span::new("Metro Off  ", Tone::Dim),
            Span::new("Count-in On", Tone::Dim),
        ]));
        let rec = matches!(self.transport, TransportState::Recording);
        let bar = Span::new(
            format!("{:^COLS$}", self.position().replace('.', " . ")),
            Tone::White,
        )
        .bold();
        lines.push(Line(vec![bar.on(if rec { Tone::Red } else { Tone::Blue })]));
        let now = self.step();
        for pad in 0..4 {
            let mut spans = vec![Span::new(format!("A{:02} ", pad + 1), Tone::Dim)];
            for s in 0..STEPS {
                let hit = self.pattern.contains(&(s, pad));
                let playing = matches!(
                    self.transport,
                    TransportState::Playing | TransportState::Recording
                ) && s == now;
                let bg = match (hit, playing) {
                    (true, _) => Some(if playing {
                        Tone::White
                    } else {
                        [Tone::Red, Tone::Yellow, Tone::Cyan, Tone::Green][pad]
                    }),
                    (false, true) => Some(Tone::Faint),
                    _ => None,
                };
                spans.push(Span {
                    text: if s % 4 == 0 && !hit { "." } else { " " }.into(),
                    fg: Tone::Dim,
                    bg,
                    bold: false,
                });
            }
            lines.push(Line(spans));
        }
    }
}

impl PanelModel for DemoModel {
    fn view(&self) -> PanelView {
        let colour = match self.mode {
            Mode::Seq => Tone::Green,
            Mode::PadFx | Mode::KnobFx => Tone::Orange,
            Mode::Sample => Tone::Blue,
        };
        let pads = std::array::from_fn(|i| {
            let mut tags = String::new();
            if self.muted[i] {
                tags.push('M');
            }
            if self.looped[i] {
                tags.push('L');
            }
            let age = self.now - self.flashed[i];
            PadLook {
                name: self.names[i].clone(),
                color: colour,
                lit: !self.names[i].is_empty(),
                flash: if age < FLASH {
                    (1.0 - age / FLASH) as f32
                } else {
                    0.0
                },
                selected: i == self.selected,
                muted: self.muted[i],
                tags,
                level: None,
            }
        });
        let names = self.knob_names();
        let mut dials = BTreeMap::new();
        for (i, (name, value)) in names.into_iter().enumerate() {
            dials.insert(
                ["k1", "k2", "k3"][i],
                DialLook {
                    label: name.to_string(),
                    display: value,
                    value: self.knobs[i],
                    active: false,
                    led: None,
                },
            );
        }
        dials.insert(
            "mainvolume",
            DialLook {
                label: "MAIN VOL".into(),
                display: format!("{:.0}%", self.main_volume * 100.0),
                value: self.main_volume,
                active: false,
                led: None,
            },
        );
        dials.insert(
            "fader",
            DialLook {
                label: "PAD VOL".into(),
                display: format!("{:+.1}dB", (self.fader - 0.7) * 30.0),
                value: self.fader,
                active: true,
                led: None,
            },
        );
        dials.insert(
            "encoder",
            DialLook {
                label: if self.mode == Mode::Seq {
                    "playhead"
                } else {
                    "pad"
                }
                .into(),
                ..DialLook::default()
            },
        );
        PanelView {
            display: Display {
                tabs: std::array::from_fn(|i| Tab {
                    label: match (self.mode, i) {
                        (Mode::Seq, 0) => format!("{:.2}", self.bpm),
                        (Mode::Seq, 1) => "GBL".into(),
                        (Mode::Seq, _) => "Rec Quant".into(),
                        (_, 0) => "Trim".into(),
                        (_, 1) => "Tune".into(),
                        _ => "Filter".into(),
                    },
                    active: self.tabs[i],
                }),
                cols: COLS,
                rows: ROWS,
                lines: self.screen(),
            },
            pads,
            lights: self.lights(),
            dials,
            meters: Meters {
                left: self.peak.0,
                right: self.peak.1,
                ..Meters::default()
            },
            transport: Transport {
                state: self.transport,
                position: self.position(),
                sequence: "Seq 01".into(),
                bpm: format!("{:.1} BPM", self.bpm),
            },
            bank: self.bank,
            shift: self.shift,
            power: false,
            project: "demo".into(),
            status: self.status.clone(),
            ..PanelView::default()
        }
    }

    fn act(&mut self, action: PanelAction) {
        match action {
            PanelAction::PadDown {
                pad,
                velocity,
                shift,
                ..
            } => self.pad_down(pad, velocity, shift),
            PanelAction::PadUp { .. }
            | PanelAction::Release { .. }
            | PanelAction::Pressure { .. }
            | PanelAction::Explain(_)
            | PanelAction::Row(_) => {}
            PanelAction::Press { control, shift, .. } => self.press(control, shift),
            PanelAction::Turn { control, steps, .. } => self.turn(control, steps),
            PanelAction::Set { control, value } => match control {
                "fader" => self.fader = value,
                "k1" => self.knobs[0] = value,
                "k2" => self.knobs[1] = value,
                "k3" => self.knobs[2] = value,
                _ => {}
            },
            PanelAction::Dead { control, .. } => {
                let label = by_id(control).map_or(control, |b| b.label);
                self.status = format!("{label} does nothing in {}", self.mode.title());
            }
        }
    }

    fn tick(&mut self, now: f64) -> bool {
        let dt = (now - self.now).clamp(0.0, 0.5) as f32;
        self.now = now;
        if let TransportState::CountIn { of, .. } = self.transport {
            let beat = self.beats() as u8;
            self.transport = if beat >= of {
                self.started = now;
                TransportState::Recording
            } else {
                TransportState::CountIn { beat: beat + 1, of }
            };
        }
        let decay = (-dt * 5.0).exp();
        self.peak = (self.peak.0 * decay, self.peak.1 * decay);
        let flashing = self.flashed.iter().any(|t| now - t < FLASH);
        flashing || self.peak.0 > 0.01 || self.transport != TransportState::Stopped
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::panel::model::Contact;

    fn press(m: &mut DemoModel, control: &'static str) {
        m.act(PanelAction::Press {
            control,
            contact: Contact::Mouse,
            shift: m.shift,
        });
    }

    #[test]
    fn seq_rec_arms_play_counts_in_then_records() {
        let mut m = DemoModel::with_drum_names();
        m.tick(10.0);
        press(&mut m, "seqrecord");
        assert_eq!(m.view().transport.state, TransportState::Armed);
        assert_eq!(m.view().light("seqrecord"), Light::Lit);
        press(&mut m, "play");
        m.tick(10.1);
        assert_eq!(
            m.view().transport.state,
            TransportState::CountIn { beat: 1, of: 4 }
        );
        m.tick(10.0 + 3.5 * 60.0 / 94.0);
        assert_eq!(
            m.view().transport.state,
            TransportState::CountIn { beat: 4, of: 4 }
        );
        m.tick(10.0 + 4.1 * 60.0 / 94.0);
        assert_eq!(m.view().transport.state, TransportState::Recording);
        press(&mut m, "stop");
        assert_eq!(m.view().transport.state, TransportState::Stopped);
    }

    #[test]
    fn shift_is_sticky_and_the_next_control_uses_it_up() {
        let mut m = DemoModel::with_drum_names();
        press(&mut m, "shift");
        assert!(m.view().shift);
        assert!(
            m.view().display.lines[0]
                .0
                .iter()
                .any(|s| s.text.contains("SHIFT"))
        );
        m.act(PanelAction::PadDown {
            pad: 0,
            velocity: 100,
            contact: Contact::Touch(1),
            shift: true,
        });
        assert!(!m.view().shift);
        assert!(m.status.contains("FULL LEVEL"), "{}", m.status);
        assert_eq!(m.view().pads[0].flash, 0.0, "a SHIFT press does not play");
    }

    #[test]
    fn controls_dead_in_sequence_mode_say_so() {
        let mut m = DemoModel::with_drum_names();
        assert_eq!(m.view().light("chop"), Light::On);
        press(&mut m, "seq");
        let v = m.view();
        assert_eq!(v.light("chop"), Light::Dead);
        assert_eq!(v.light("seq"), Light::Lit);
        m.act(PanelAction::Dead {
            control: "chop",
            shift: false,
        });
        assert_eq!(m.view().status, "CHOP does nothing in Sequence Mode");
    }

    #[test]
    fn every_screen_fits_the_display_grid() {
        let mut m = DemoModel::with_drum_names();
        for mode in ["sample", "seq", "padfx", "knobfx"] {
            press(&mut m, mode);
            press(&mut m, "shift");
            let d = m.view().display;
            assert!(d.lines.len() <= d.rows, "{mode}");
            for l in &d.lines {
                assert!(l.chars() <= d.cols, "{mode}: {} chars", l.chars());
            }
            press(&mut m, "shift");
        }
    }
}
