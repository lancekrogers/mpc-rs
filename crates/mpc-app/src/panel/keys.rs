//! Keyboard: the table's key specs ("z", "Z", "%", "shift+f1", "ctrl+r") matched against
//! egui key events. Characters are read on a US layout from the key's position, so a
//! shifted digit is the same key with SHIFT whatever the logical key reports.

use std::collections::BTreeMap;

use egui::{Key, Modifiers};

use super::table::{BINDINGS, Binding};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Variant {
    Press,
    Shift,
    Up,
    Down,
    ShiftUp,
    ShiftDown,
}

impl Variant {
    pub fn shifted(self) -> bool {
        matches!(self, Variant::Shift | Variant::ShiftUp | Variant::ShiftDown)
    }
}

/// A key on a US layout: the unshifted and shifted characters it types.
const CHARS: &[(Key, char, char)] = &[
    (Key::Num1, '1', '!'),
    (Key::Num2, '2', '@'),
    (Key::Num3, '3', '#'),
    (Key::Num4, '4', '$'),
    (Key::Num5, '5', '%'),
    (Key::Num6, '6', '^'),
    (Key::Num7, '7', '&'),
    (Key::Num8, '8', '*'),
    (Key::Num9, '9', '('),
    (Key::Num0, '0', ')'),
    (Key::Minus, '-', '_'),
    (Key::Equals, '=', '+'),
    (Key::OpenBracket, '[', '{'),
    (Key::CloseBracket, ']', '}'),
    (Key::Backslash, '\\', '|'),
    (Key::Semicolon, ';', ':'),
    (Key::Quote, '\'', '"'),
    (Key::Comma, ',', '<'),
    (Key::Period, '.', '>'),
    (Key::Slash, '/', '?'),
    (Key::Backtick, '`', '~'),
];

const NAMED: &[(Key, &str)] = &[
    (Key::F1, "f1"),
    (Key::F2, "f2"),
    (Key::F3, "f3"),
    (Key::F4, "f4"),
    (Key::F5, "f5"),
    (Key::F6, "f6"),
    (Key::F7, "f7"),
    (Key::F8, "f8"),
    (Key::F9, "f9"),
    (Key::F10, "f10"),
    (Key::Tab, "tab"),
    (Key::Enter, "enter"),
    (Key::Backspace, "backspace"),
    (Key::Escape, "escape"),
    (Key::Space, "space"),
    (Key::ArrowLeft, "left"),
    (Key::ArrowRight, "right"),
    (Key::ArrowUp, "up"),
    (Key::ArrowDown, "down"),
];

/// Logical keys that are a shifted character of another key.
fn fold(key: Key) -> (Key, bool) {
    match key {
        Key::Colon => (Key::Semicolon, true),
        Key::Plus => (Key::Equals, true),
        Key::Questionmark => (Key::Slash, true),
        Key::Exclamationmark => (Key::Num1, true),
        Key::Pipe => (Key::Backslash, true),
        Key::OpenCurlyBracket => (Key::OpenBracket, true),
        Key::CloseCurlyBracket => (Key::CloseBracket, true),
        k => (k, false),
    }
}

/// The key a press or release belongs to, and whether it carries an implied SHIFT.
pub fn base_key(key: Key, physical: Option<Key>) -> (Key, bool) {
    fold(physical.unwrap_or(key))
}

fn letter(key: Key) -> Option<char> {
    let name = key.name();
    let mut chars = name.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) if c.is_ascii_uppercase() => Some(c.to_ascii_lowercase()),
        _ => None,
    }
}

/// The spec a key event spells, as written in the table.
pub fn spec_of(key: Key, physical: Option<Key>, modifiers: Modifiers) -> Option<String> {
    let (key, implied) = base_key(key, physical);
    let shift = modifiers.shift || implied;
    let ctrl = modifiers.ctrl || modifiers.command;
    if modifiers.alt {
        return None;
    }
    if let Some((_, name)) = NAMED.iter().find(|(k, _)| *k == key) {
        return Some(match (ctrl, shift) {
            (true, _) => format!("ctrl+{name}"),
            (false, true) => format!("shift+{name}"),
            (false, false) => (*name).to_string(),
        });
    }
    let (plain, shifted) = if let Some(c) = letter(key) {
        (c, c.to_ascii_uppercase())
    } else {
        let (_, p, s) = CHARS.iter().find(|(k, _, _)| *k == key)?;
        (*p, *s)
    };
    Some(if ctrl {
        format!("ctrl+{plain}")
    } else if shift {
        shifted.to_string()
    } else {
        plain.to_string()
    })
}

/// Key spec to the control it reaches.
#[derive(Debug)]
pub struct KeyIndex {
    map: BTreeMap<&'static str, (&'static Binding, Variant)>,
}

impl KeyIndex {
    /// Panics on a key bound twice, as term-mpc's index throws.
    pub fn new() -> Self {
        let mut map = BTreeMap::new();
        let mut add = |keys: &'static [&'static str], b: &'static Binding, v: Variant| {
            for k in keys {
                if let Some((prior, _)) = map.insert(*k, (b, v)) {
                    panic!("key {k:?} is bound to both {} and {}", prior.id, b.id);
                }
            }
        };
        for b in BINDINGS.iter() {
            add(b.keys, b, Variant::Press);
            add(b.shift_keys, b, Variant::Shift);
            if let Some(t) = &b.turn {
                add(t.up, b, Variant::Up);
                add(t.down, b, Variant::Down);
                add(t.shift_up, b, Variant::ShiftUp);
                add(t.shift_down, b, Variant::ShiftDown);
            }
        }
        Self { map }
    }

    pub fn get(&self, spec: &str) -> Option<(&'static Binding, Variant)> {
        self.map.get(spec).copied()
    }

    #[cfg(test)]
    pub fn specs(&self) -> impl Iterator<Item = &'static str> + '_ {
        self.map.keys().copied()
    }
}

/// The key that types `spec`: (key, shift, ctrl).
#[cfg(test)]
pub fn keys_for(spec: &str) -> Option<(Key, bool, bool)> {
    let (ctrl, rest) = match spec.strip_prefix("ctrl+") {
        Some(r) => (true, r),
        None => (false, spec),
    };
    let (shift, rest) = match rest.strip_prefix("shift+") {
        Some(r) => (true, r),
        None => (false, rest),
    };
    if let Some((k, _)) = NAMED.iter().find(|(_, n)| *n == rest) {
        return Some((*k, shift, ctrl));
    }
    let mut chars = rest.chars();
    let c = chars.next()?;
    if chars.next().is_some() {
        return None;
    }
    if c.is_ascii_alphabetic() {
        let key = Key::from_name(&c.to_ascii_uppercase().to_string())?;
        return Some((key, shift || c.is_ascii_uppercase(), ctrl));
    }
    if let Some((k, _, _)) = CHARS.iter().find(|(_, p, _)| *p == c) {
        return Some((*k, shift, ctrl));
    }
    CHARS
        .iter()
        .find(|(_, _, s)| *s == c)
        .map(|(k, _, _)| (*k, true, ctrl))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mods(shift: bool, ctrl: bool) -> Modifiers {
        Modifiers {
            shift,
            ctrl,
            ..Modifiers::NONE
        }
    }

    #[test]
    fn every_spec_in_the_table_is_typed_by_one_key_and_reads_back() {
        let index = KeyIndex::new();
        let mut n = 0;
        for spec in index.specs() {
            let (key, shift, ctrl) = keys_for(spec).unwrap_or_else(|| panic!("{spec}"));
            assert_eq!(spec_of(key, None, mods(shift, ctrl)).as_deref(), Some(spec));
            assert_eq!(
                spec_of(key, Some(key), mods(shift, ctrl)).as_deref(),
                Some(spec)
            );
            n += 1;
        }
        assert!(n > 90, "{n}");
    }

    #[test]
    fn shifted_symbols_read_the_same_from_logical_or_physical_keys() {
        let s = mods(true, false);
        assert_eq!(spec_of(Key::Exclamationmark, None, s).as_deref(), Some("!"));
        assert_eq!(
            spec_of(Key::Exclamationmark, Some(Key::Num1), s).as_deref(),
            Some("!")
        );
        assert_eq!(spec_of(Key::Num5, Some(Key::Num5), s).as_deref(), Some("%"));
        assert_eq!(spec_of(Key::Colon, None, s).as_deref(), Some(":"));
        assert_eq!(
            spec_of(Key::Plus, None, Modifiers::NONE).as_deref(),
            Some("+")
        );
        assert_eq!(spec_of(Key::Z, Some(Key::Z), s).as_deref(), Some("Z"));
        assert_eq!(
            spec_of(Key::Z, None, mods(false, true)).as_deref(),
            Some("ctrl+z")
        );
        assert_eq!(spec_of(Key::Tab, None, s).as_deref(), Some("shift+tab"));
        assert_eq!(
            spec_of(Key::Slash, None, mods(false, true)).as_deref(),
            Some("ctrl+/")
        );
        assert_eq!(base_key(Key::Exclamationmark, None), (Key::Num1, true));
        assert_eq!(
            base_key(Key::Colon, Some(Key::Semicolon)),
            (Key::Semicolon, false)
        );
    }

    #[test]
    fn the_index_finds_the_control_and_its_variant() {
        let index = KeyIndex::new();
        let (b, v) = index.get("Z").unwrap();
        assert_eq!((b.id, v), ("pad1", Variant::Shift));
        let (b, v) = index.get("y").unwrap();
        assert_eq!((b.id, v), ("k1", Variant::Up));
        let (b, v) = index.get("shift+left").unwrap();
        assert_eq!((b.id, v), ("encoder", Variant::ShiftDown));
        assert_eq!(index.get("tab").unwrap().0.id, "shift");
        assert!(index.get("ctrl+x").is_none());
    }
}
