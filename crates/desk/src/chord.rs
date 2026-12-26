//! Key chords such as `ctrl+l`, `shift+tab` or a single key, read into what is held and what is
//! pressed. Each desk turns them into the keys of its own platform.

use crate::Refusal;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Modifier {
    Control,
    Alt,
    Shift,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Key {
    Named(Named),
    /// F1 to F24.
    Function(u8),
    /// One UTF-16 unit, as keyboard layouts count characters.
    Char(char),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Named {
    Enter,
    Tab,
    Escape,
    Space,
    Backspace,
    Delete,
    Insert,
    Home,
    End,
    PageUp,
    PageDown,
    Up,
    Down,
    Left,
    Right,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Chord {
    /// The modifiers in the order they were named, pressed before the key and let go after it.
    pub held: Vec<Modifier>,
    pub key: Key,
}

pub(crate) fn read(combo: &str) -> Result<Chord, Refusal> {
    let mut held = Vec::new();
    let mut key = None;
    for part in combo.to_lowercase().split('+').map(str::trim) {
        if matches!(part, "win" | "windows" | "meta") {
            return Err(Refusal::new("The Windows key acts on the whole system and is refused."));
        }
        if let Some(modifier) = modifier(part) {
            held.push(modifier);
            continue;
        }
        if key.is_some() {
            return Err(Refusal::new(format!("Only one key besides Ctrl, Alt and Shift: {combo}")));
        }
        key = Some(if let Some(named) = named(part) {
            Key::Named(named)
        } else if let Some(number) = function_key(part) {
            Key::Function(number)
        } else if let Some(c) = single_character(part) {
            Key::Char(c)
        } else {
            return Err(Refusal::new(format!("Unknown key: {part}")));
        });
    }
    let key = key.ok_or_else(|| Refusal::new(format!("The key itself is missing: {combo}")))?;
    Ok(Chord { held, key })
}

fn modifier(part: &str) -> Option<Modifier> {
    match part {
        "ctrl" | "control" | "strg" => Some(Modifier::Control),
        "alt" => Some(Modifier::Alt),
        "shift" => Some(Modifier::Shift),
        _ => None,
    }
}

fn named(part: &str) -> Option<Named> {
    Some(match part {
        "enter" => Named::Enter,
        "tab" => Named::Tab,
        "esc" | "escape" => Named::Escape,
        "space" => Named::Space,
        "backspace" => Named::Backspace,
        "delete" | "del" => Named::Delete,
        "insert" => Named::Insert,
        "home" => Named::Home,
        "end" => Named::End,
        "pageup" => Named::PageUp,
        "pagedown" => Named::PageDown,
        "up" => Named::Up,
        "down" => Named::Down,
        "left" => Named::Left,
        "right" => Named::Right,
        _ => return None,
    })
}

fn function_key(part: &str) -> Option<u8> {
    let number: u8 = part.strip_prefix('f').filter(|rest| !rest.is_empty())?.trim().parse().ok()?;
    (1..=24).contains(&number).then_some(number)
}

fn single_character(part: &str) -> Option<char> {
    let mut chars = part.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) if c.len_utf16() == 1 => Some(c),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chord_reads_into_its_modifiers_and_key() {
        let chord = read("Ctrl+Shift+F5").unwrap();
        assert_eq!(chord, Chord { held: vec![Modifier::Control, Modifier::Shift], key: Key::Function(5) });
        assert_eq!(read("pagedown").unwrap().key, Key::Named(Named::PageDown));
        assert_eq!(read("alt+ß").unwrap().key, Key::Char('ß'));
    }
}
