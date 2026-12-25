//! Key chords such as `ctrl+l`, `shift+tab` or a single key, read into virtual keys.

use crate::Refusal;

pub(crate) const SHIFT: u16 = 0x10;
pub(crate) const CONTROL: u16 = 0x11;
pub(crate) const ALT: u16 = 0x12;
pub(crate) const RETURN: u16 = 0x0D;
pub(crate) const TAB: u16 = 0x09;
pub(crate) const UP: u16 = 0x26;
pub(crate) const DOWN: u16 = 0x28;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Chord {
    /// The modifiers in the order they were named, pressed before the key and let go after it.
    pub held: Vec<u16>,
    pub key: u16,
}

/// Reads a chord. `layout` answers the way `VkKeyScan` does: the key in the low byte, with
/// 0x100 set when the character needs Shift, and `None` when the keyboard has no such key.
pub(crate) fn parse(combo: &str, layout: impl Fn(char) -> Option<u16>) -> Result<Chord, Refusal> {
    let mut held = Vec::new();
    let mut key = 0;
    for part in combo.to_lowercase().split('+').map(str::trim) {
        if matches!(part, "win" | "windows" | "meta") {
            return Err(Refusal::new("The Windows key acts on the whole system and is refused."));
        }
        if let Some(modifier) = modifier(part) {
            held.push(modifier);
            continue;
        }
        if key != 0 {
            return Err(Refusal::new(format!("Only one key besides Ctrl, Alt and Shift: {combo}")));
        }
        key = if let Some(named) = named(part) {
            named
        } else if let Some(number) = function_key(part) {
            0x6F + number
        } else if let Some(c) = single_character(part) {
            let scan = layout(c).ok_or_else(|| Refusal::new(format!("This keyboard has no such key: {part}")))?;
            if scan & 0x100 != 0 && !held.contains(&SHIFT) {
                held.push(SHIFT);
            }
            scan & 0xFF
        } else {
            return Err(Refusal::new(format!("Unknown key: {part}")));
        };
    }
    if key == 0 {
        return Err(Refusal::new(format!("The key itself is missing: {combo}")));
    }
    Ok(Chord { held, key })
}

fn modifier(part: &str) -> Option<u16> {
    match part {
        "ctrl" | "control" | "strg" => Some(CONTROL),
        "alt" => Some(ALT),
        "shift" => Some(SHIFT),
        _ => None,
    }
}

fn named(part: &str) -> Option<u16> {
    Some(match part {
        "enter" => RETURN,
        "tab" => TAB,
        "esc" | "escape" => 0x1B,
        "space" => 0x20,
        "backspace" => 0x08,
        "delete" | "del" => 0x2E,
        "insert" => 0x2D,
        "home" => 0x24,
        "end" => 0x23,
        "pageup" => 0x21,
        "pagedown" => 0x22,
        "up" => UP,
        "down" => DOWN,
        "left" => 0x25,
        "right" => 0x27,
        _ => return None,
    })
}

fn function_key(part: &str) -> Option<u16> {
    let number: u16 = part.strip_prefix('f').filter(|rest| !rest.is_empty())?.trim().parse().ok()?;
    (1..=24).contains(&number).then_some(number)
}

// One UTF-16 unit, as the keyboard layout counts characters.
fn single_character(part: &str) -> Option<char> {
    let mut chars = part.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) if c.len_utf16() == 1 => Some(c),
        _ => None,
    }
}

pub(crate) fn is_extended(vk: u16) -> bool {
    matches!(vk, 0x21..=0x28 | 0x2D | 0x2E)
}

#[cfg(test)]
mod tests {
    use super::*;

    // A US layout for the few characters the tests need.
    fn us(c: char) -> Option<u16> {
        match c {
            'a'..='z' => Some(c.to_ascii_uppercase() as u16),
            '0'..='9' => Some(c as u16),
            '?' => Some(0x1BF),
            _ => None,
        }
    }

    fn chord(held: &[u16], key: u16) -> Result<Chord, Refusal> {
        Ok(Chord { held: held.to_vec(), key })
    }

    #[test]
    fn a_single_key_has_nothing_held() {
        assert_eq!(parse("enter", us), chord(&[], 0x0D));
        assert_eq!(parse("a", us), chord(&[], 0x41));
    }

    #[test]
    fn modifiers_are_held_in_the_order_named() {
        assert_eq!(parse("ctrl+shift+tab", us), chord(&[CONTROL, SHIFT], 0x09));
        assert_eq!(parse("Alt+F4", us), chord(&[ALT], 0x73));
        assert_eq!(parse("strg + control + l", us), chord(&[CONTROL, CONTROL], 0x4C));
    }

    #[test]
    fn every_named_key_is_known() {
        let named = [
            ("tab", 0x09), ("esc", 0x1B), ("escape", 0x1B), ("space", 0x20), ("backspace", 0x08), ("delete", 0x2E),
            ("del", 0x2E), ("insert", 0x2D), ("home", 0x24), ("end", 0x23), ("pageup", 0x21), ("pagedown", 0x22),
            ("up", 0x26), ("down", 0x28), ("left", 0x25), ("right", 0x27),
        ];
        for (name, vk) in named {
            assert_eq!(parse(name, us), chord(&[], vk), "{name}");
        }
    }

    #[test]
    fn function_keys_run_from_f1_to_f24() {
        assert_eq!(parse("f1", us), chord(&[], 0x70));
        assert_eq!(parse("f24", us), chord(&[], 0x87));
        assert_eq!(parse("f25", us), Err(Refusal::new("Unknown key: f25")));
        assert_eq!(parse("f0", us), Err(Refusal::new("Unknown key: f0")));
    }

    #[test]
    fn a_character_that_needs_shift_holds_it_once() {
        assert_eq!(parse("?", us), chord(&[SHIFT], 0xBF));
        assert_eq!(parse("shift+?", us), chord(&[SHIFT], 0xBF));
        assert_eq!(parse("ctrl+?", us), chord(&[CONTROL, SHIFT], 0xBF));
    }

    #[test]
    fn the_windows_key_is_refused() {
        for combo in ["win+r", "ctrl+windows", "meta"] {
            assert_eq!(parse(combo, us), Err(Refusal::new("The Windows key acts on the whole system and is refused.")));
        }
    }

    #[test]
    fn a_second_key_is_refused_with_the_chord_as_written() {
        assert_eq!(parse("Ctrl+A+B", us), Err(Refusal::new("Only one key besides Ctrl, Alt and Shift: Ctrl+A+B")));
    }

    #[test]
    fn a_chord_of_modifiers_alone_misses_its_key() {
        assert_eq!(parse("Ctrl+Shift", us), Err(Refusal::new("The key itself is missing: Ctrl+Shift")));
    }

    #[test]
    fn unknown_and_empty_parts_are_named() {
        assert_eq!(parse("ctrl+banana", us), Err(Refusal::new("Unknown key: banana")));
        assert_eq!(parse("ctrl+", us), Err(Refusal::new("Unknown key: ")));
        assert_eq!(parse("ctrl+\u{1D11E}", us), Err(Refusal::new("Unknown key: \u{1D11E}")));
    }

    #[test]
    fn a_character_the_keyboard_lacks_is_refused() {
        assert_eq!(parse("ctrl+ß", us), Err(Refusal::new("This keyboard has no such key: ß")));
    }

    #[test]
    fn arrows_and_the_editing_block_are_extended_keys() {
        for vk in [0x2E, 0x2D, 0x24, 0x23, 0x21, 0x22, 0x26, 0x28, 0x25, 0x27] {
            assert!(is_extended(vk));
        }
        assert!(!is_extended(0x0D));
        assert!(!is_extended(0x41));
    }
}
