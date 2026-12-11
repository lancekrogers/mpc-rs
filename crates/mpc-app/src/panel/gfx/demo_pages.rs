//! Demo lists, grids, the compressor and popups.

use std::sync::Arc;

use mpc_core::wav::Sample;

use super::data::*;
use super::demo::{knob, params, sample_base, status};
use super::icons::Icon;
use super::theme::Ink;

pub(super) fn push(out: &mut Vec<(&'static str, Screen)>, kick: Arc<Sample>, knobfx: SampleScreen) {
    let song_row = |seq: &str, bpm: &str, bars: &str, repeats: Option<&str>| Row {
        label: seq.into(),
        middle: bpm.into(),
        value: bars.into(),
        ink: Ink::Accent,
        badge: repeats.map(str::to_string),
        ..Row::default()
    };
    out.push((
        "song",
        Screen::List(ListScreen {
            status: status(0.02),
            buttons: [
                Some(Button::text("Export", Ink::Text)),
                Some(Button::text("Remove", Ink::Text)),
                Some(Button::text("Insert", Ink::Text)),
            ],
            rows: vec![
                song_row("Seq A01", "90.00 BPM", "4 bars", None),
                song_row("Seq A02", "90.00 BPM", "4 bars", Some("x2")),
                song_row("Seq A03", "90.00 BPM", "4 bars", None),
                song_row("Seq A02", "90.00 BPM", "4 bars", None),
                song_row("Seq A04", "90.00 BPM", "8 bars", Some("x4")),
                song_row("Seq A01", "90.00 BPM", "4 bars", None),
                song_row("Seq A06", "92.50 BPM", "2 bars", None),
            ],
            selected: Some(4),
            select_ink: Some(Ink::Blue),
            ..ListScreen::default()
        }),
    ));

    let folders = [
        "808", "Bass", "Break", "Claps", "Cymbals", "FX", "Hats", "Keys", "Kicks",
    ];
    out.push((
        "browser-folders",
        Screen::List(ListScreen {
            status: status(0.02),
            buttons: [None, Some(Button::boxed("Internal", false)), None],
            rows: folders
                .iter()
                .map(|f| Row::new(Icon::Folder, *f, ""))
                .collect(),
            selected: Some(0),
            footer: Some(Footer {
                dim: String::new(),
                bright: "Samples".into(),
            }),
            ..ListScreen::default()
        }),
    ));
    let files: Vec<Row> = (1..=14)
        .map(|i| Row::new(Icon::File, format!("Snare-Tight-{i:02} MP.wav"), ""))
        .collect();
    out.push((
        "browser-files",
        Screen::List(ListScreen {
            status: status(0.02),
            buttons: [
                Some(Button {
                    label: "Back".into(),
                    icon: Icon::Back,
                    ..Button::default()
                }),
                Some(Button::boxed("Internal", false)),
                Some(Button::boxed("Preview", true)),
            ],
            rows: files,
            selected: Some(9),
            top: 0,
            footer: Some(Footer {
                dim: "Samples/".into(),
                bright: "Snares".into(),
            }),
            ..ListScreen::default()
        }),
    ));

    let back = Some(Button {
        label: "Back".into(),
        icon: Icon::Back,
        ..Button::default()
    });
    out.push((
        "input-config",
        Screen::List(ListScreen {
            status: status(0.75),
            buttons: [back.clone(), None, None],
            rows: vec![
                Row::new(Icon::Input, "Source", "Mic"),
                Row::new(Icon::Speaker, "Monitor", "Auto"),
                Row::new(Icon::Threshold, "Threshold", "-40 dB"),
                Row::new(Icon::Length, "Rec Length", "Free"),
                Row::new(Icon::Fx, "Rec Input Effects", "Off"),
            ],
            selected: Some(0),
            ..ListScreen::default()
        }),
    ));
    out.push((
        "fader-menu",
        Screen::List(ListScreen {
            status: status(0.02),
            buttons: [back.clone(), None, Some(Button::boxed("ON", true))],
            rows: vec![
                Row::new(Icon::Speaker, "Pad Volume", ""),
                Row::new(Icon::Pan, "Pad Pan", ""),
                Row::new(Icon::Tune, "Pad Tune", ""),
                Row::new(Icon::Attack, "Pad Amp Attack", ""),
                Row::new(Icon::Decay, "Pad Amp Decay", ""),
                Row::new(Icon::Filter, "Pad Filter Cutoff", ""),
                Row::new(Icon::Speaker, "Kit Volume", ""),
            ],
            selected: Some(0),
            ..ListScreen::default()
        }),
    ));
    out.push((
        "midi-config",
        Screen::List(ListScreen {
            status: status(0.02),
            buttons: [back.clone(), None, Some(Button::text("v1.2.0", Ink::Text))],
            rows: vec![
                Row::new(Icon::Midi, "MIDI Port", "External"),
                Row::new(Icon::Midi, "MIDI In Channel", "All"),
                Row::new(Icon::Midi, "MIDI Out Channel", "1"),
                Row::new(Icon::Input, "Pad MIDI In", "Off"),
                Row::new(Icon::Output, "Pad MIDI Out", "Always"),
                Row::new(Icon::Input, "MIDI Sync In", "Off"),
                Row::new(Icon::Output, "MIDI Sync Out", "Off"),
                Row::new(Icon::Midi, "MIDI Thru", "Off"),
                Row::new(Icon::Midi, "Receive Program Change", "Off"),
                Row::new(Icon::Output, "CV/Sync Out", "Off"),
            ],
            selected: Some(7),
            top: 0,
            ..ListScreen::default()
        }),
    ));
    out.push((
        "project-menu",
        Screen::List(ListScreen {
            status: status(0.02),
            buttons: [back, None, None],
            rows: vec![
                Row::new(Icon::Project, "Load Project", ""),
                Row::new(Icon::Project, "Save Project", ""),
                Row::new(Icon::Project, "New Project", ""),
                Row::new(Icon::Card, "SD Card Access", ""),
            ],
            selected: Some(0),
            ..ListScreen::default()
        }),
    ));
    let fx_row = |icon: Icon, name: &str| Row {
        ink: Ink::Text,
        ..Row::new(icon, name, "")
    };
    out.push((
        "knobfx-select",
        Screen::List(ListScreen {
            status: status(0.02),
            buttons: [
                Some(Button::text("LP Filter", Ink::Accent)),
                Some(Button::text("All Pads", Ink::Text)),
                Some(Button::boxed("Bypass", false)),
            ],
            rows: vec![
                Row {
                    ink: Ink::Accent,
                    ..fx_row(Icon::Filter, "LP Filter")
                },
                fx_row(Icon::Filter, "BP Filter"),
                fx_row(Icon::Fx, "Bus Compressor"),
                fx_row(Icon::Fx, "Limiter"),
                fx_row(Icon::Fx, "Pumper"),
                fx_row(Icon::Fx, "Transient"),
                fx_row(Icon::Fx, "Reverb Small"),
                fx_row(Icon::Fx, "Phaser"),
            ],
            selected: Some(0),
            params: Some(params(
                [
                    knob("Frequency", 1.0),
                    knob("Resonance", 0.05),
                    Some(Knob::new("-", 0.0)),
                ],
                None,
                false,
            )),
            ..ListScreen::default()
        }),
    ));

    out.push((
        "name-entry",
        Screen::NameEntry(NameScreen {
            status: status(0.02),
            buttons: [
                Some(Button::text("Cancel", Ink::Text)),
                Some(Button::text("Erase", Ink::Red)),
                Some(Button::text("Do It!", Ink::Blue)),
            ],
            prompt: "Create name".into(),
            name: "MySample 1".into(),
            cursor: 9,
            target: "Internal".into(),
            shift: true,
        }),
    ));

    let fx_names = [
        "Half Speed",
        "Chorus",
        "Flanger",
        "Phaser",
        "Comb Filter",
        "LP Filter",
        "HP Filter",
        "BP Filter",
        "Ring Mod",
        "LoFi",
        "Color",
        "Granulator",
        "Beat Repeat",
        "Rev Stepper",
        "Delay",
        "Reverb",
    ];
    let mut cells: Vec<Cell> = fx_names
        .iter()
        .map(|n| Cell {
            label: (*n).into(),
            ink: Ink::Accent,
            ..Cell::default()
        })
        .collect();
    cells[3].state = CellState::Selected;
    cells[14].state = CellState::On;
    out.push((
        "padfx",
        Screen::Grid(GridScreen {
            status: status(0.02),
            buttons: [Some(Button::boxed("Latch", false)), None, None],
            cells,
            big: None,
            params: Some(params(
                [
                    knob("Feedback", 0.5),
                    knob("Speed", 0.4),
                    knob("Range", 0.5),
                ],
                None,
                false,
            )),
        }),
    ));

    let glyph = |i: usize| -> Vec<f32> {
        (0..12)
            .map(|k| {
                let x = (k + i * 3) as f32;
                (0.5 + 0.45 * (x * (0.4 + i as f32 * 0.07)).sin()).round_ties_even() * 0.8 + 0.1
            })
            .collect()
    };
    let mut flex: Vec<Cell> = (0..16)
        .map(|i| Cell {
            glyph: Some(if i == 0 { vec![0.5, 0.5] } else { glyph(i) }),
            ink: Ink::Magenta,
            ..Cell::default()
        })
        .collect();
    flex[1].state = CellState::On;
    out.push((
        "flexbeat",
        Screen::Grid(GridScreen {
            status: status(0.14),
            buttons: [
                Some(Button::text("Snare Repeat", Ink::Magenta)),
                None,
                Some(Button::boxed("Quantize", false)),
            ],
            cells: flex,
            big: None,
            params: Some(params(
                [knob("Loop", 0.0), None, knob("Mix", 1.0)],
                None,
                false,
            )),
        }),
    ));

    let tc: Vec<Cell> = (0..16)
        .map(|i| Cell {
            label: format!("A{}", i + 1),
            state: if [0, 1, 6, 7].contains(&i) {
                CellState::On
            } else {
                CellState::Off
            },
            ..Cell::default()
        })
        .collect();
    out.push((
        "time-correct",
        Screen::Grid(GridScreen {
            status: status(0.02),
            buttons: [
                Some(Button::text("Cancel", Ink::Red)),
                Some(Button::text("All", Ink::Text)),
                Some(Button::text("Do It!", Ink::Blue)),
            ],
            cells: tc,
            big: Some("Q 1/16".into()),
            params: Some(params(
                [None, knob("Shift", 0.5), knob("Swing", 0.0)],
                None,
                false,
            )),
        }),
    ));

    let levels: Vec<Cell> = (0..16)
        .map(|i| Cell {
            label: format!("{:+}", i - 3),
            level: Some((i + 1) as f32 / 16.0),
            state: if i == 3 {
                CellState::Selected
            } else {
                CellState::Off
            },
            ink: Ink::Accent,
            ..Cell::default()
        })
        .collect();
    out.push((
        "levels16",
        Screen::Grid(GridScreen {
            status: status(0.02),
            buttons: [None, Some(Button::text("16 Levels: Tune", Ink::Text)), None],
            cells: levels,
            big: None,
            params: None,
        }),
    ));

    let names = [
        "kick", "snare", "hihat", "clap", "tick", "rim", "tom", "perc",
    ];
    let mutes: Vec<Cell> = (0..16)
        .map(|i| Cell {
            label: names
                .get(i)
                .map_or(format!("A{:02}", i + 1), |s| (*s).to_string()),
            state: if [1, 5, 9].contains(&i) {
                CellState::Muted
            } else {
                CellState::On
            },
            ink: Ink::Amber,
            level: Some([0.8, 0.6, 0.5, 0.7][i % 4]),
            ..Cell::default()
        })
        .collect();
    out.push((
        "mutes",
        Screen::Grid(GridScreen {
            status: status(0.5),
            buttons: [None, Some(Button::text("Mute", Ink::Red)), None],
            cells: mutes,
            big: None,
            params: Some(params(
                [
                    Some(Knob {
                        value: "-2.0dB".into(),
                        ..Knob::new("Volume", 0.8)
                    }),
                    Some(Knob {
                        value: "C".into(),
                        centred: true,
                        ..Knob::new("Pan", 0.5)
                    }),
                    None,
                ],
                Some(0),
                false,
            )),
        }),
    ));

    out.push((
        "compressor",
        Screen::Compressor(CompressorScreen {
            status: status(0.42),
            color: false,
            bypass: false,
            input: [
                Level {
                    level: 0.6,
                    peak: 0.8,
                    clip: false,
                },
                Level {
                    level: 0.55,
                    peak: 0.75,
                    clip: false,
                },
            ],
            reduction_db: 4.5,
            amount: 0.3,
            params: params(
                [
                    knob("Attack", 0.6),
                    knob("Release", 0.6),
                    knob("Amount", 0.3),
                ],
                None,
                true,
            ),
        }),
    ));

    out.push((
        "popup-16level",
        Screen::Popup {
            under: Box::new(Screen::Sample(sample_base(kick))),
            popup: Popup {
                title: "16 Level".into(),
                value: "Tune".into(),
                ..Popup::default()
            },
        },
    ));
    out.push((
        "popup-knobfx",
        Screen::Popup {
            under: Box::new(Screen::Sample(knobfx)),
            popup: Popup {
                title: "Knob FX".into(),
                value: "LP Filter".into(),
                icon: Icon::Filter,
                ink: Ink::Accent,
            },
        },
    ));
}
