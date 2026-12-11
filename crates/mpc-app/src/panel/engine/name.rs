//! Name entry, shared by song export and Save Project: the ENCODER picks the character under
//! the cursor (SHIFT for capitals), a push moves on, -/+ move, B2 erases one and SHIFT+B2 all,
//! B3 Do It, B1 Cancel.

use super::EngineModel;
use super::screen::{Button, Screen};
use crate::panel::data::ScreenData;
use crate::panel::model::{Line, Span, Tone};

const LOWER: &str = " abcdefghijklmnopqrstuvwxyz0123456789-_.";
const UPPER: &str = " ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789-_.";
const MAX: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NameFor {
    #[default]
    SongAudio,
    SaveProject,
}

#[derive(Debug, Default)]
pub struct NameUi {
    pub title: String,
    pub hint: String,
    pub chars: Vec<char>,
    pub pos: usize,
    pub purpose: NameFor,
}

pub fn open(m: &mut EngineModel, title: &str, initial: &str, hint: String, purpose: NameFor) {
    let chars: Vec<char> = initial.chars().take(MAX).collect();
    m.ui.name = NameUi {
        title: title.into(),
        hint,
        pos: chars.len(),
        chars,
        purpose,
    };
    m.set_screen(super::screen::ScreenId::Name);
    m.say(format!(
        "{title}: ENCODER picks letters, push moves on, B3 Do It, B1 Cancel"
    ));
}

fn text(m: &EngineModel) -> String {
    m.ui.name.chars.iter().collect()
}

fn turn_char(m: &mut EngineModel, dir: i32, shift: bool) {
    let set: Vec<char> = if shift { UPPER } else { LOWER }.chars().collect();
    let n = &mut m.ui.name;
    let cur = n.chars.get(n.pos).copied().unwrap_or(' ');
    let at = set
        .iter()
        .position(|c| *c == cur)
        .or_else(|| set.iter().position(|c| c.eq_ignore_ascii_case(&cur)))
        .unwrap_or(0) as i32;
    let next = set[(at + dir).rem_euclid(set.len() as i32) as usize];
    if n.pos >= n.chars.len() {
        if n.chars.len() < MAX {
            n.chars.push(next);
        }
    } else {
        n.chars[n.pos] = next;
    }
}

fn done(m: &mut EngineModel) {
    let name = text(m).trim().to_string();
    if name.is_empty() {
        let t = m.ui.name.title.clone();
        m.say(format!("{t}: enter a name first"));
        return;
    }
    let purpose = m.ui.name.purpose;
    m.close_menu();
    match purpose {
        NameFor::SongAudio => super::song::export_audio(m, &name),
        NameFor::SaveProject => super::project::save_as(m, &name),
    }
}

pub struct NameScreen;
pub static NAME: NameScreen = NameScreen;

impl Screen for NameScreen {
    fn title(&self, m: &EngineModel) -> String {
        m.ui.name.title.clone()
    }

    fn body(&self, m: &EngineModel, out: &mut Vec<Line>) {
        let n = &m.ui.name;
        out.push(Line::default());
        let mut spans = vec![Span::new("  ", Tone::Text)];
        for (i, c) in n.chars.iter().chain(std::iter::once(&' ')).enumerate() {
            let s = Span::new(c.to_string(), Tone::White).bold();
            spans.push(if i == n.pos {
                Span::new(c.to_string(), Tone::Black)
                    .on(Tone::Yellow)
                    .bold()
            } else {
                s
            });
        }
        out.push(Line(spans));
        out.push(Line::default());
        out.push(Line(vec![Span::new(format!("  {}", n.hint), Tone::Dim)]));
        out.push(Line::default());
        out.push(Line(vec![Span::new(
            "  ENCODER letter (SHIFT capitals)  push next",
            Tone::Faint,
        )]));
        out.push(Line(vec![Span::new(
            "  -/+ move  B2 erase (SHIFT all)",
            Tone::Faint,
        )]));
    }

    fn button(&self, _m: &EngineModel, b: usize, shift: bool) -> Option<Button> {
        Some(match b {
            0 => Button::new("CANCEL", false),
            1 => Button::new(if shift { "CLEAR" } else { "ERASE" }, false),
            _ => Button::new("DO IT", false),
        })
    }

    fn press(&self, m: &mut EngineModel, b: usize, shift: bool) {
        match b {
            0 => {
                let t = m.ui.name.title.to_lowercase();
                m.close_menu();
                m.say(format!("{t} cancelled"));
            }
            1 => {
                let n = &mut m.ui.name;
                if shift {
                    n.chars.clear();
                    n.pos = 0;
                } else if n.pos < n.chars.len() {
                    n.chars.remove(n.pos);
                } else if n.chars.pop().is_some() {
                    n.pos = n.chars.len();
                }
            }
            _ => done(m),
        }
    }

    fn encoder(&self, _m: &EngineModel) -> Option<&'static str> {
        Some("letter")
    }

    fn turn_encoder(&self, m: &mut EngineModel, dir: i32, shift: bool) {
        turn_char(m, dir, shift);
    }

    fn push(&self, m: &mut EngineModel, _shift: bool) -> bool {
        let n = &mut m.ui.name;
        if n.pos >= n.chars.len() && n.chars.len() < MAX {
            n.chars.push(' ');
        }
        n.pos = (n.pos + 1).min(n.chars.len());
        true
    }

    fn minus_plus(&self, m: &mut EngineModel, dir: i32) -> bool {
        let n = &mut m.ui.name;
        n.pos = (n.pos as i32 + dir).clamp(0, n.chars.len() as i32) as usize;
        true
    }

    fn pad(&self, m: &mut EngineModel, _local: usize, _v: u8) -> super::screen::PadUse {
        m.say("naming: the ENCODER picks letters");
        super::screen::PadUse::Used
    }

    fn data(&self, m: &EngineModel) -> ScreenData {
        ScreenData {
            page: text(m),
            ..ScreenData::default()
        }
    }
}
