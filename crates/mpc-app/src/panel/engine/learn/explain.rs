//! "What is this?": every control in two plain lines, what it does and what it does after
//! SHIFT or when held, with the lesson that teaches it.

use super::lessons::LESSONS;
use crate::panel::model::Card;
use crate::panel::table::{PAD_IDS, by_id, pad_binding};

pub struct Entry {
    pub id: &'static str,
    pub does: &'static str,
    pub more: &'static str,
    /// The id of the lesson that teaches it.
    pub lesson: Option<&'static str>,
}

const fn e(
    id: &'static str,
    does: &'static str,
    more: &'static str,
    lesson: Option<&'static str>,
) -> Entry {
    Entry {
        id,
        does,
        more,
        lesson,
    }
}

static PAD: Entry = e(
    "pad",
    "Plays the sound on it in the bank shown at the top left. In SEQ it picks a sequence; in PAD FX it is an effect.",
    "",
    Some("pads"),
);

pub static ENTRIES: [Entry; 35] = [
    e(
        "sample",
        "Sample mode: pads play their sounds and the screen edits the chosen pad.",
        "After SHIFT: INPUT CONFIG, the input's settings. Held with a pad, it chooses the pad without playing it.",
        Some("pad-settings"),
    ),
    e(
        "seq",
        "Sequence mode: the screen shows sequences, the loops you record; pads pick one.",
        "After SHIFT: STEP EDIT, to change recorded hits one by one.",
        Some("first-beat"),
    ),
    e(
        "padfx",
        "Pad effects: each pad becomes an effect that works while you hold it (B1 keeps it on).",
        "After SHIFT: FLEX BEAT, effects that rearrange the playing beat.",
        Some("effects"),
    ),
    e(
        "knobfx",
        "Turns the knob effect on or off; while it is on, K1 to K3 set it.",
        "After SHIFT: FX SELECT, to choose the effect and the pads that go through it.",
        Some("effects"),
    ),
    e(
        "chop",
        "Cuts the chosen pad's sound into slices that play from the pads.",
        "After SHIFT: NOTE ON, the pad plays only while held instead of to its end.",
        Some("trim-chop"),
    ),
    e(
        "loop",
        "Makes the chosen pad's sound repeat while it plays (loop).",
        "After SHIFT: REVERSE, the sound plays backwards.",
        None,
    ),
    e(
        "mute",
        "Mute mode: tap pads to silence them and tap again to bring them back.",
        "After SHIFT: UNMUTE ALL. Held instead of tapped, mute mode ends when you let go.",
        None,
    ),
    e(
        "16levels",
        "Spreads the chosen pad over all 16 pads, each a step louder (or higher, or brighter).",
        "After SHIFT: TYPE, what the 16 steps change.",
        None,
    ),
    e(
        "samplerecord",
        "Opens sample recording: tap a pad to record a sound onto it from your input.",
        "After SHIFT: RECALL, the last seconds the recording page heard, onto a free pad.",
        Some("sampling"),
    ),
    e(
        "seqrecord",
        "Gets a sequence ready to record (armed); PLAY starts it. While recording, it stops recording.",
        "After SHIFT: RECALL, what you last played without recording.",
        Some("first-beat"),
    ),
    e(
        "play",
        "Plays the sequence from the start (the song, on the song page).",
        "After SHIFT: CONTINUE, from where it stopped.",
        Some("first-beat"),
    ),
    e(
        "stop",
        "Stops playing and recording.",
        "Pressed twice quickly, it silences every sound at once.",
        Some("first-beat"),
    ),
    e(
        "erase",
        "Then a pad: erases its sound; while playing, its hits as the beat passes.",
        "After SHIFT: COPY, a pad and then where to copy it.",
        Some("fix-it"),
    ),
    e(
        "noterepeat",
        "Hold a pad and it repeats in time; B1 to B3 choose how fast.",
        "After SHIFT: TRIPLET, repeats in threes.",
        None,
    ),
    e(
        "padbank",
        "The next bank of 16 sounds on the same pads: eight banks, A to H.",
        "After SHIFT: PREV BANK. Held with PAD 1 to 8, it jumps to that bank.",
        Some("pads"),
    ),
    e(
        "sampleselect",
        "Lists the sound files you can put on the chosen pad (sample select).",
        "After SHIFT: SAVE SAMPLE, writes the chosen pad's sound to a file.",
        Some("sampling"),
    ),
    e(
        "taptempo",
        "Tap it in time with the music to set the tempo.",
        "Held, the ENCODER sets the tempo. After SHIFT: METRO, the click.",
        None,
    ),
    e(
        "shift",
        "Tap it, then a control: that control does its red name. Or hold it while you press.",
        "Tapped again before another control, it lets go.",
        Some("pads"),
    ),
    e(
        "minus",
        "Lowers the value on the screen, or moves down a list.",
        "After SHIFT: UNDO, takes back the last change and names it.",
        Some("fix-it"),
    ),
    e(
        "plus",
        "Raises the value on the screen, or moves up a list.",
        "After SHIFT: REDO, brings back what UNDO took.",
        Some("fix-it"),
    ),
    e(
        "b1",
        "Does what the screen shows above it: opens a page or runs a command.",
        "After SHIFT: the screen's second command, where it shows one.",
        Some("pad-settings"),
    ),
    e(
        "b2",
        "Does what the screen shows above it: opens a page or runs a command.",
        "After SHIFT: the screen's second command, where it shows one.",
        Some("pad-settings"),
    ),
    e(
        "b3",
        "Does what the screen shows above it: opens a page or runs a command.",
        "After SHIFT: the screen's second command, where it shows one.",
        Some("pad-settings"),
    ),
    e(
        "k1",
        "Sets the value named on it and on the screen; drag up or down.",
        "After SHIFT: the second value some pages have (ZOOM, KIT VOL).",
        Some("trim-chop"),
    ),
    e(
        "k2",
        "Sets the value named on it and on the screen; drag up or down.",
        "After SHIFT: the second value some pages have (ZOOM, KIT VOL).",
        Some("trim-chop"),
    ),
    e(
        "k3",
        "Sets the value named on it and on the screen; drag up or down.",
        "After SHIFT: the second value some pages have (ZOOM, KIT VOL).",
        Some("trim-chop"),
    ),
    e(
        "fader",
        "Sets the chosen pad's volume, or what SHIFT then PAD 9 picked for it.",
        "In STEP EDIT it nudges the chosen hit earlier or later.",
        None,
    ),
    e(
        "encoder",
        "Turn it to move through a list or change a value; push it to choose.",
        "Turned while TAP TEMPO is held, it sets the tempo.",
        Some("sampling"),
    ),
    e(
        "mainvolume",
        "How loud everything is (MAIN VOLUME).",
        "Saved with the project.",
        None,
    ),
    e(
        "inputpick",
        "Settings: the input to record from, touch, the coach line, big lists.",
        "MENU lists it beside every other page.",
        None,
    ),
    e(
        "help",
        "MENU: every page and the buttons that reach it; the lessons are at the top.",
        "Press it again, or Esc, to close it.",
        None,
    ),
    e(
        "coach",
        "The next step in plain words, worked out from what the app is doing now.",
        "When it offers an undo, tapping it undoes.",
        None,
    ),
    e(
        "explain",
        "What is this? The next control you touch is explained here instead of used.",
        "Press it again to cancel.",
        None,
    ),
    e(
        "display",
        "The screen: the page of the mode you are in. A list on it can be tapped.",
        "Tap a row to choose it, tap it again to use it.",
        None,
    ),
    e(
        "learn",
        "The lesson's buttons: go BACK a step, SKIP a step, or QUIT the lesson.",
        "Your own project is put back as it was when a lesson ends.",
        None,
    ),
];

/// The entry for `id`, if it has one.
pub fn entry(id: &str) -> Option<&'static Entry> {
    if PAD_IDS.contains(&id) {
        return Some(&PAD);
    }
    let key = if id.starts_with("learn") { "learn" } else { id };
    ENTRIES.iter().find(|e| e.id == key)
}

/// The name a control is printed with.
pub fn name(id: &str) -> String {
    match id {
        "display" => "SCREEN".into(),
        "coach" => "COACH LINE".into(),
        "learn1" | "learn2" | "learn3" => "LESSON BUTTONS".into(),
        _ => by_id(id).map_or(id.to_uppercase(), |b| {
            crate::panel::controls::cap_label(id, b.label).to_string()
        }),
    }
}

fn lesson_name(id: Option<&str>) -> String {
    match id.and_then(|id| LESSONS.iter().position(|l| l.id == id)) {
        Some(i) => format!("Taught in lesson {}: {}.", i + 1, LESSONS[i].name),
        None => "No lesson covers it yet; MENU shows where it is used.".into(),
    }
}

/// The card for `id`.
pub fn card(id: &str) -> Card {
    let Some(e) = entry(id) else {
        return Card {
            title: name(id),
            lines: vec!["Not explained yet.".into()],
        };
    };
    let more = match PAD_IDS.iter().position(|p| *p == id) {
        Some(i) => {
            let b = pad_binding(i);
            format!(
                "After SHIFT: {}, the red name under it.",
                b.shift_label.unwrap_or("")
            )
        }
        None => e.more.to_string(),
    };
    Card {
        title: name(id),
        lines: vec![e.does.into(), more, lesson_name(e.lesson)],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::panel::layout::Layout;
    use egui::{Pos2, Rect, vec2};

    #[test]
    fn every_control_on_the_panel_is_explained_and_names_a_real_lesson() {
        for (w, h) in [
            (1280.0, 800.0),
            (800.0, 480.0),
            (800.0, 1280.0),
            (400.0, 860.0),
        ] {
            let screen = Rect::from_min_size(Pos2::ZERO, vec2(w, h));
            for l in [Layout::new(screen), Layout::with_band(screen)] {
                for c in &l.controls {
                    let e = entry(c.id).unwrap_or_else(|| panic!("{} has no entry", c.id));
                    assert!(!e.does.is_empty(), "{}", c.id);
                    let card = card(c.id);
                    assert_eq!(card.lines.len(), 3, "{}", c.id);
                    assert!(card.lines.iter().all(|l| !l.is_empty()), "{}", c.id);
                }
            }
        }
        for e in &ENTRIES {
            if let Some(id) = e.lesson {
                assert!(LESSONS.iter().any(|l| l.id == id), "{} names {id}", e.id);
            }
        }
        assert!(entry("display").is_some());
    }
}
