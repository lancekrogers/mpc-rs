//! Every control: what is printed on it, the keys that reach it and the action it names.
//! Mirrors term-mpc's control table; `bindings.json` is that table exported, and a test
//! keeps the two identical.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    Mode,
    PadPlay,
    Record,
    Util,
    Screen,
    Pad,
    App,
}

#[cfg(test)]
impl Group {
    pub fn name(self) -> &'static str {
        match self {
            Group::Mode => "mode",
            Group::PadPlay => "padplay",
            Group::Record => "record",
            Group::Util => "util",
            Group::Screen => "screen",
            Group::Pad => "pad",
            Group::App => "app",
        }
    }
}

/// Keys that turn a control (knobs, fader, encoder, main volume, arrows).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Turn {
    pub up: &'static [&'static str],
    pub down: &'static [&'static str],
    pub shift_up: &'static [&'static str],
    pub shift_down: &'static [&'static str],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Binding {
    pub id: &'static str,
    pub group: Group,
    pub label: &'static str,
    pub shift_label: Option<&'static str>,
    /// A shorter SHIFT label for narrow places.
    pub short: Option<&'static str>,
    pub keys: &'static [&'static str],
    pub shift_keys: &'static [&'static str],
    pub turn: Option<Turn>,
    pub action: Option<&'static str>,
    pub shift_action: Option<&'static str>,
    pub turn_action: Option<&'static str>,
    /// Pad 0-15, knob 0-2 or button 0-2.
    pub arg: Option<u8>,
    pub modifier: Option<&'static str>,
    /// Drawn on the panel (false: keyboard only).
    pub panel: bool,
    pub help: Option<&'static str>,
}

const NONE: &[&str] = &[];

const fn base(id: &'static str, group: Group, label: &'static str) -> Binding {
    Binding {
        id,
        group,
        label,
        shift_label: None,
        short: None,
        keys: NONE,
        shift_keys: NONE,
        turn: None,
        action: None,
        shift_action: None,
        turn_action: None,
        arg: None,
        modifier: None,
        panel: true,
        help: None,
    }
}

/// A panel button with a SHIFT function.
#[allow(clippy::too_many_arguments)]
const fn button(
    id: &'static str,
    group: Group,
    label: &'static str,
    shift_label: &'static str,
    keys: &'static [&'static str],
    shift_keys: &'static [&'static str],
    action: &'static str,
    shift_action: &'static str,
) -> Binding {
    Binding {
        shift_label: Some(shift_label),
        keys,
        shift_keys,
        action: Some(action),
        shift_action: Some(shift_action),
        ..base(id, group, label)
    }
}

const fn with_modifier(b: Binding, modifier: &'static str) -> Binding {
    Binding {
        modifier: Some(modifier),
        ..b
    }
}

const fn help(b: Binding, help: &'static str) -> Binding {
    Binding {
        help: Some(help),
        ..b
    }
}

const fn screen_button(
    i: u8,
    key: &'static [&'static str],
    shift: &'static [&'static str],
) -> Binding {
    const IDS: [&str; 3] = ["b1", "b2", "b3"];
    Binding {
        keys: key,
        shift_keys: shift,
        action: Some("button"),
        shift_action: Some("button"),
        arg: Some(i),
        help: Some("page / function shown on the screen"),
        ..base(IDS[i as usize], Group::Screen, IDS_LABEL[i as usize])
    }
}
const IDS_LABEL: [&str; 3] = ["B1", "B2", "B3"];

const fn knob(
    i: u8,
    up: &'static [&'static str],
    down: &'static [&'static str],
    shift_up: &'static [&'static str],
    shift_down: &'static [&'static str],
) -> Binding {
    const IDS: [&str; 3] = ["k1", "k2", "k3"];
    const LABELS: [&str; 3] = ["K1", "K2", "K3"];
    Binding {
        turn: Some(Turn {
            up,
            down,
            shift_up,
            shift_down,
        }),
        turn_action: Some("knob"),
        arg: Some(i),
        help: Some("knob: parameter shown on the screen"),
        ..base(IDS[i as usize], Group::Screen, LABELS[i as usize])
    }
}

const fn turn_only(
    id: &'static str,
    label: &'static str,
    up: &'static [&'static str],
    down: &'static [&'static str],
    action: &'static str,
) -> Binding {
    Binding {
        turn: Some(Turn {
            up,
            down,
            shift_up: NONE,
            shift_down: NONE,
        }),
        turn_action: Some(action),
        ..base(id, Group::Screen, label)
    }
}

pub const PAD_IDS: [&str; 16] = [
    "pad1", "pad2", "pad3", "pad4", "pad5", "pad6", "pad7", "pad8", "pad9", "pad10", "pad11",
    "pad12", "pad13", "pad14", "pad15", "pad16",
];
const PAD_LABELS: [&str; 16] = [
    "PAD 1", "PAD 2", "PAD 3", "PAD 4", "PAD 5", "PAD 6", "PAD 7", "PAD 8", "PAD 9", "PAD 10",
    "PAD 11", "PAD 12", "PAD 13", "PAD 14", "PAD 15", "PAD 16",
];

const fn pad(
    i: u8,
    shift_label: &'static str,
    short: &'static str,
    key: &'static [&'static str],
    shift_key: &'static [&'static str],
    shift_action: &'static str,
) -> Binding {
    Binding {
        shift_label: Some(shift_label),
        short: Some(short),
        keys: key,
        shift_keys: shift_key,
        action: Some("pad"),
        shift_action: Some(shift_action),
        arg: Some(i),
        ..base(PAD_IDS[i as usize], Group::Pad, PAD_LABELS[i as usize])
    }
}

const fn app(
    id: &'static str,
    label: &'static str,
    keys: &'static [&'static str],
    action: &'static str,
    help_text: &'static str,
) -> Binding {
    Binding {
        keys,
        action: Some(action),
        panel: false,
        help: Some(help_text),
        ..base(id, Group::App, label)
    }
}

use Group::*;

pub static BINDINGS: [Binding; 56] = [
    with_modifier(
        help(
            button(
                "sample",
                Mode,
                "SAMPLE",
                "INPUT CONFIG",
                &["f1", "ctrl+a"],
                &["shift+f1"],
                "modeSample",
                "inputConfig",
            ),
            "Sample Mode; hold + pad selects without playing",
        ),
        "sample",
    ),
    with_modifier(
        help(
            button(
                "seq",
                Mode,
                "SEQ",
                "STEP EDIT",
                &["f2", "ctrl+w"],
                &["shift+f2"],
                "modeSeq",
                "stepEdit",
            ),
            "Sequence Mode",
        ),
        "seq",
    ),
    button(
        "padfx",
        Mode,
        "PAD FX",
        "FLEX BEAT",
        &["f3", "ctrl+p"],
        &["shift+f3"],
        "padFx",
        "flexBeat",
    ),
    button(
        "knobfx",
        Mode,
        "KNOB FX",
        "FX SELECT",
        &["f4", "ctrl+k"],
        &["shift+f4"],
        "knobFx",
        "fxSelect",
    ),
    help(
        button(
            "chop",
            PadPlay,
            "CHOP",
            "NOTE ON",
            &["5", "f5"],
            &["%", "shift+f5"],
            "chop",
            "noteOn",
        ),
        "chop the selected pad / back to trim",
    ),
    help(
        button(
            "loop",
            PadPlay,
            "LOOP",
            "REVERSE",
            &["g", "f6"],
            &["G", "shift+f6"],
            "loop",
            "reverse",
        ),
        "loop the selected pad",
    ),
    with_modifier(
        help(
            button(
                "mute",
                PadPlay,
                "MUTE",
                "UNMUTE ALL",
                &["m", "f7"],
                &["M", "shift+f7"],
                "mute",
                "unmuteAll",
            ),
            "mute mode: pads mute/unmute",
        ),
        "mute",
    ),
    help(
        button(
            "16levels",
            PadPlay,
            "16 LEVELS",
            "TYPE",
            &["6", "f8"],
            &["^", "shift+f8"],
            "sixteenLevels",
            "sixteenType",
        ),
        "selected pad across all 16 pads",
    ),
    help(
        button(
            "samplerecord",
            Record,
            "SAMPLE REC",
            "RECALL",
            &["f9", "ctrl+e"],
            &["shift+f9"],
            "sampleRecord",
            "sampleRecall",
        ),
        "Sample Record: tap a pad to record into it",
    ),
    help(
        button(
            "seqrecord",
            Record,
            "SEQ REC",
            "RECALL",
            &["f10", "ctrl+r"],
            &["shift+f10"],
            "seqRecord",
            "seqRecall",
        ),
        "arm / punch sequence recording",
    ),
    help(
        button(
            "play",
            Record,
            "PLAY",
            "CONTINUE",
            &["p"],
            &["P"],
            "play",
            "continue",
        ),
        "play from the start",
    ),
    Binding {
        keys: &["."],
        action: Some("stop"),
        help: Some("stop; twice quickly stops all audio"),
        ..base("stop", Record, "STOP")
    },
    with_modifier(
        help(
            button(
                "erase",
                Util,
                "ERASE",
                "COPY",
                &["backspace"],
                &["shift+backspace"],
                "erase",
                "copy",
            ),
            "then a pad: erase its sample / events / sequence",
        ),
        "erase",
    ),
    with_modifier(
        help(
            button(
                "noterepeat",
                Util,
                "NOTE REPEAT",
                "TRIPLET",
                &["n"],
                &["N"],
                "noteRepeat",
                "triplet",
            ),
            "held pads repeat; B1-B3 pick the division",
        ),
        "noteRepeat",
    ),
    with_modifier(
        help(
            button(
                "padbank",
                Util,
                "PAD BANK",
                "PREV BANK",
                &["b"],
                &["B"],
                "bankNext",
                "bankPrev",
            ),
            "next bank A-H; hold + pad 1-8 jumps",
        ),
        "padBank",
    ),
    help(
        button(
            "sampleselect",
            Util,
            "SAMPLE SEL",
            "SAVE SAMPLE",
            &[";"],
            &[":"],
            "sampleSelect",
            "saveSample",
        ),
        "browse samples for the selected pad",
    ),
    with_modifier(
        help(
            button(
                "taptempo",
                Util,
                "TAP TEMPO",
                "METRO",
                &["t"],
                &["T"],
                "tapTempo",
                "metro",
            ),
            "tap the tempo; hold + encoder sets BPM",
        ),
        "tapTempo",
    ),
    Binding {
        keys: &["tab", "shift+tab"],
        action: Some("shift"),
        modifier: Some("shift"),
        help: Some("secondary functions (sticky: tap, then the control)"),
        ..base("shift", Util, "SHIFT")
    },
    help(
        button(
            "minus",
            Util,
            "\u{2212}",
            "UNDO",
            &["-"],
            &["_", "ctrl+z"],
            "minus",
            "undo",
        ),
        "decrease / previous",
    ),
    help(
        button(
            "plus",
            Util,
            "+",
            "REDO",
            &["="],
            &["+", "ctrl+y"],
            "plus",
            "redo",
        ),
        "increase / next",
    ),
    screen_button(0, &["7"], &["&"]),
    screen_button(1, &["8"], &["*"]),
    screen_button(2, &["9"], &["("]),
    knob(0, &["y"], &["h"], &["Y"], &["H"]),
    knob(1, &["u"], &["j"], &["U"], &["J"]),
    knob(2, &["i"], &["k"], &["I"], &["K"]),
    help(
        turn_only("fader", "FADER", &["o"], &["l"], "fader"),
        "pad volume (SHIFT+PAD 9 picks)",
    ),
    Binding {
        keys: &["enter"],
        shift_keys: &["shift+enter"],
        turn: Some(Turn {
            up: &["right"],
            down: &["left"],
            shift_up: &["shift+right"],
            shift_down: &["shift+left"],
        }),
        action: Some("push"),
        shift_action: Some("push"),
        turn_action: Some("encoder"),
        help: Some("turn / push"),
        ..base("encoder", Screen, "ENCODER")
    },
    turn_only("mainvolume", "MAIN VOLUME", &["]"], &["["], "mainVolume"),
    pad(0, "FULL LEVEL", "FULL LVL", &["z"], &["Z"], "fullLevel"),
    pad(1, "HALF SEQ", "HALF SEQ", &["x"], &["X"], "halfSeq"),
    pad(2, "DOUBLE SEQ", "DBL SEQ", &["c"], &["C"], "doubleSeq"),
    pad(3, "COUNT-IN", "COUNT-IN", &["v"], &["V"], "countIn"),
    pad(4, "COMPRESSOR", "COMP", &["a"], &["A"], "compressor"),
    pad(5, "HALF SPEED", "HALF SPD", &["s"], &["S"], "halfSpeed"),
    pad(6, "DOUBLE SPEED", "DBL SPD", &["d"], &["D"], "doubleSpeed"),
    pad(7, "MIDI CONFIG", "MIDI CFG", &["f"], &["F"], "midiConfig"),
    pad(8, "FADER", "FADER", &["q"], &["Q"], "faderMenu"),
    pad(9, "REC QUANTIZE", "REC QNT", &["w"], &["W"], "recQuantize"),
    pad(10, "RESAMPLE", "RESAMPLE", &["e"], &["E"], "resample"),
    pad(11, "SONG", "SONG", &["r"], &["R"], "song"),
    pad(12, "TRIM SAMPLE", "TRIM", &["1"], &["!"], "trimSample"),
    pad(
        13,
        "TIME CORRECT",
        "TIME COR",
        &["2"],
        &["@"],
        "timeCorrect",
    ),
    pad(14, "WARP", "WARP", &["3"], &["#"], "warp"),
    pad(15, "PROJECT", "PROJECT", &["4"], &["$"], "project"),
    Binding {
        shift_label: Some("CONTINUE"),
        keys: &["space"],
        shift_keys: &["shift+space"],
        action: Some("playStop"),
        shift_action: Some("continue"),
        panel: false,
        help: Some("play, or stop when playing"),
        ..base("playstop", App, "PLAY/STOP")
    },
    Binding {
        turn: Some(Turn {
            up: &["up"],
            down: &["down"],
            shift_up: NONE,
            shift_down: NONE,
        }),
        turn_action: Some("arrows"),
        panel: false,
        help: Some("up/down a list; on a value, raise/lower it (as +/\u{2212})"),
        ..base("arrows", App, "\u{2191}/\u{2193}")
    },
    app(
        "explain",
        "EXPLAIN",
        &["\\", "ctrl+/"],
        "explain",
        "explain mode: the next control says what it does here instead of doing it",
    ),
    app("help", "HELP", &["?"], "help", "this list"),
    app(
        "guide",
        "GUIDE",
        &["ctrl+g"],
        "guide",
        "the lessons: pick one, skip or go back a step",
    ),
    app(
        "back",
        "BACK",
        &["escape"],
        "back",
        "close / disarm / back to SAMPLE",
    ),
    app(
        "quit",
        "QUIT",
        &["ctrl+c", "ctrl+q"],
        "quit",
        "quit (saves)",
    ),
    app(
        "save",
        "SAVE",
        &["ctrl+s"],
        "save",
        "save the project now (it also auto-saves)",
    ),
    app(
        "load",
        "RELOAD",
        &["ctrl+o"],
        "load",
        "reload the project from disk",
    ),
    app(
        "inputtest",
        "INPUT TEST",
        &["ctrl+t"],
        "inputTest",
        "play a sound and check the input hears it",
    ),
    app(
        "inputpick",
        "INPUT",
        &["ctrl+d"],
        "inputPick",
        "choose the input device",
    ),
];

/// Controls only this panel has: the coach line, which a tap uses when it offers an undo.
pub static PANEL_ONLY: [Binding; 1] = [app(
    "coach",
    "COACH",
    NONE,
    "coach",
    "the next step in plain words; a tap undoes what it names",
)];

pub fn by_id(id: &str) -> Option<&'static Binding> {
    BINDINGS
        .iter()
        .chain(PANEL_ONLY.iter())
        .find(|b| b.id == id)
}

/// The binding for pad `i` (0 = pad 1).
pub fn pad_binding(i: usize) -> &'static Binding {
    &BINDINGS[PAD_START + i]
}

const PAD_START: usize = 29;

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn strs(v: Option<&Value>) -> Vec<&str> {
        v.and_then(Value::as_array)
            .map(|a| a.iter().map(|s| s.as_str().unwrap()).collect())
            .unwrap_or_default()
    }

    fn opt<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
        v.get(key).map(|s| s.as_str().unwrap())
    }

    #[test]
    fn the_table_matches_the_exported_term_mpc_table() {
        let json: Value = serde_json::from_str(include_str!("bindings.json")).unwrap();
        let theirs = json["bindings"].as_array().unwrap();
        assert_eq!(theirs.len(), BINDINGS.len());
        for (b, t) in BINDINGS.iter().zip(theirs) {
            assert_eq!(b.id, t["id"].as_str().unwrap());
            let id = b.id;
            assert_eq!(b.group.name(), t["group"].as_str().unwrap(), "{id}");
            assert_eq!(b.label, t["label"].as_str().unwrap(), "{id}");
            assert_eq!(b.shift_label, opt(t, "shiftLabel"), "{id}");
            assert_eq!(b.short, opt(t, "short"), "{id}");
            assert_eq!(b.keys, strs(t.get("keys")).as_slice(), "{id}");
            assert_eq!(b.shift_keys, strs(t.get("shiftKeys")).as_slice(), "{id}");
            match (&b.turn, t.get("turn")) {
                (None, None) => {}
                (Some(turn), Some(tt)) => {
                    assert_eq!(turn.up, strs(tt.get("up")).as_slice(), "{id}");
                    assert_eq!(turn.down, strs(tt.get("down")).as_slice(), "{id}");
                    assert_eq!(turn.shift_up, strs(tt.get("shiftUp")).as_slice(), "{id}");
                    assert_eq!(
                        turn.shift_down,
                        strs(tt.get("shiftDown")).as_slice(),
                        "{id}"
                    );
                }
                other => panic!("{id}: turn differs: {other:?}"),
            }
            assert_eq!(b.action, opt(t, "action"), "{id}");
            assert_eq!(b.shift_action, opt(t, "shiftAction"), "{id}");
            assert_eq!(b.turn_action, opt(t, "turnAction"), "{id}");
            assert_eq!(
                b.arg.map(u64::from),
                t.get("arg").map(|a| a.as_u64().unwrap()),
                "{id}"
            );
            assert_eq!(b.modifier, opt(t, "modifier"), "{id}");
            assert_eq!(b.panel, t["panel"].as_bool().unwrap(), "{id}");
            assert_eq!(b.help, opt(t, "help"), "{id}");
        }
    }

    #[test]
    fn pads_are_found_by_index() {
        for i in 0..16 {
            let b = pad_binding(i);
            assert_eq!(b.id, format!("pad{}", i + 1));
            assert_eq!(b.arg, Some(i as u8));
        }
        assert_eq!(by_id("stop").unwrap().label, "STOP");
        assert!(by_id("nope").is_none());
    }
}
