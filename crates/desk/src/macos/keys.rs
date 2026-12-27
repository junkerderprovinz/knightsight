//! Key chords such as `cmd+l` as the virtual key codes of a Mac keyboard. A code names a place
//! on the keyboard, whatever the layout, so a character is looked up on the layout in use.

use crate::Refusal;

/// Return, Tab and the modifier keys, by their place.
pub const RETURN: u16 = 0x24;
pub const TAB: u16 = 0x30;
pub const COMMAND: u16 = 0x37;
pub const SHIFT: u16 = 0x38;
pub const OPTION: u16 = 0x3A;
pub const CONTROL: u16 = 0x3B;

/// F1 to F20. A Mac keyboard stops there.
pub const FUNCTION: [u16; 20] = [0x7A, 0x78, 0x63, 0x76, 0x60, 0x61, 0x62, 0x64, 0x65, 0x6D, 0x67, 0x6F, 0x69, 0x6B, 0x71, 0x6A, 0x40, 0x4F, 0x50, 0x5A];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Modifiers {
    pub control: bool,
    pub option: bool,
    pub shift: bool,
    pub command: bool,
}

impl Modifiers {
    pub const SHIFT: Modifiers = Modifiers { control: false, option: false, shift: true, command: false };
    pub const OPTION: Modifiers = Modifiers { control: false, option: true, shift: false, command: false };

    fn add(&mut self, other: Modifiers) {
        self.control |= other.control;
        self.option |= other.option;
        self.shift |= other.shift;
        self.command |= other.command;
    }
}

/// Finds the key that types a character on the keyboard layout in use, so that cmd+z presses
/// the key that says Z on a German keyboard too.
pub trait Layout {
    fn key(&self, c: char) -> Option<(u16, Modifiers)>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Chord {
    pub modifiers: Modifiers,
    pub key: u16,
}

pub fn chord(combo: &str, layout: &dyn Layout) -> Result<Chord, Refusal> {
    let mut modifiers = Modifiers::default();
    let mut key = None;
    for part in combo.to_lowercase().split('+').map(str::trim) {
        if matches!(part, "win" | "windows") {
            return Err(Refusal::new("A Mac has no Windows key. App shortcuts use cmd."));
        }
        if let Some(modifier) = modifier(part) {
            modifiers.add(modifier);
            continue;
        }
        if key.is_some() {
            return Err(Refusal::new(format!("Only one key besides Ctrl, Option, Shift and Cmd: {combo}")));
        }
        let no_such_key = || Refusal::new(format!("This keyboard has no such key: {part}"));
        key = Some(if let Some(code) = named(part) {
            code
        } else if let Some(number) = function_number(part) {
            *FUNCTION.get(number - 1).ok_or_else(no_such_key)?
        } else if part == "insert" {
            return Err(no_such_key());
        } else if let Some(c) = single(part) {
            let (code, needed) = layout.key(c).ok_or_else(no_such_key)?;
            modifiers.add(needed);
            code
        } else {
            return Err(Refusal::new(format!("Unknown key: {part}")));
        });
    }
    let key = key.ok_or_else(|| Refusal::new(format!("The key itself is missing: {combo}")))?;
    Ok(Chord { modifiers, key })
}

fn modifier(part: &str) -> Option<Modifiers> {
    let mut held = Modifiers::default();
    match part {
        "ctrl" | "control" | "strg" => held.control = true,
        "alt" | "option" | "opt" => held.option = true,
        "shift" => held.shift = true,
        "cmd" | "command" | "meta" => held.command = true,
        _ => return None,
    }
    Some(held)
}

fn named(part: &str) -> Option<u16> {
    Some(match part {
        "enter" | "return" => RETURN,
        "tab" => TAB,
        "esc" | "escape" => 0x35,
        "space" => 0x31,
        "backspace" => 0x33,
        "delete" | "del" => 0x75,
        "home" => 0x73,
        "end" => 0x77,
        "pageup" => 0x74,
        "pagedown" => 0x79,
        "up" => 0x7E,
        "down" => 0x7D,
        "left" => 0x7B,
        "right" => 0x7C,
        _ => return None,
    })
}

fn function_number(part: &str) -> Option<usize> {
    let number: usize = part.strip_prefix('f').filter(|rest| !rest.is_empty())?.parse().ok()?;
    (1..=24).contains(&number).then_some(number)
}

fn single(part: &str) -> Option<char> {
    let mut chars = part.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) => Some(c),
        _ => None,
    }
}

/// The flags a real keyboard sends along with a key: arrows count as keypad keys, and they,
/// Home, End, the page keys, Delete and the function keys as keys reached with Fn.
pub fn extra_flags(key: u16) -> (bool, bool) {
    match key {
        0x7B..=0x7E => (true, true),
        0x73 | 0x74 | 0x75 | 0x77 | 0x79 => (false, true),
        _ => (false, FUNCTION.contains(&key)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A US keyboard, as far as the tests need one.
    struct Us;

    impl Layout for Us {
        fn key(&self, c: char) -> Option<(u16, Modifiers)> {
            Some(match c {
                'a' => (0x00, Modifiers::default()),
                'z' => (0x06, Modifiers::default()),
                'c' => (0x08, Modifiers::default()),
                'l' => (0x25, Modifiers::default()),
                '1' => (0x12, Modifiers::default()),
                '?' => (0x2C, Modifiers::SHIFT),
                '@' => (0x25, Modifiers::OPTION),
                _ => return None,
            })
        }
    }

    fn held(control: bool, option: bool, shift: bool, command: bool) -> Modifiers {
        Modifiers { control, option, shift, command }
    }

    fn read(combo: &str) -> Result<Chord, Refusal> {
        chord(combo, &Us)
    }

    fn refused(combo: &str) -> String {
        read(combo).expect_err("the chord is refused").message
    }

    #[test]
    fn modifiers_and_a_letter_read_into_their_codes() {
        assert_eq!(read("ctrl+l"), Ok(Chord { modifiers: held(true, false, false, false), key: 0x25 }));
        assert_eq!(read("cmd+shift+z"), Ok(Chord { modifiers: held(false, false, true, true), key: 0x06 }));
        assert_eq!(read("strg+c"), Ok(Chord { modifiers: held(true, false, false, false), key: 0x08 }));
        assert_eq!(read("meta+a"), Ok(Chord { modifiers: held(false, false, false, true), key: 0x00 }));
        assert_eq!(read("opt+1"), Ok(Chord { modifiers: held(false, true, false, false), key: 0x12 }));
    }

    #[test]
    fn case_and_spaces_do_not_matter() {
        assert_eq!(read(" Ctrl + Alt + Delete "), Ok(Chord { modifiers: held(true, true, false, false), key: 0x75 }));
        assert_eq!(read("CMD+L"), Ok(Chord { modifiers: held(false, false, false, true), key: 0x25 }));
    }

    #[test]
    fn named_keys_have_their_places() {
        for (name, key) in [("enter", 0x24), ("return", 0x24), ("escape", 0x35), ("backspace", 0x33), ("pagedown", 0x79), ("up", 0x7E)] {
            assert_eq!(read(name), Ok(Chord { modifiers: Modifiers::default(), key }), "{name}");
        }
        assert_eq!(read("shift+tab"), Ok(Chord { modifiers: Modifiers::SHIFT, key: 0x30 }));
    }

    #[test]
    fn function_keys_go_up_to_twenty() {
        assert_eq!(read("f1").map(|c| c.key), Ok(0x7A));
        assert_eq!(read("F5").map(|c| c.key), Ok(0x60));
        assert_eq!(read("shift+f20"), Ok(Chord { modifiers: Modifiers::SHIFT, key: 0x5A }));
        assert_eq!(refused("f21"), "This keyboard has no such key: f21");
        assert_eq!(refused("f25"), "Unknown key: f25");
        assert_eq!(refused("f0"), "Unknown key: f0");
    }

    #[test]
    fn a_character_brings_the_modifiers_it_needs() {
        assert_eq!(read("?"), Ok(Chord { modifiers: Modifiers::SHIFT, key: 0x2C }));
        assert_eq!(read("cmd+?"), Ok(Chord { modifiers: held(false, false, true, true), key: 0x2C }));
        assert_eq!(read("shift+?"), Ok(Chord { modifiers: Modifiers::SHIFT, key: 0x2C }));
        assert_eq!(read("ctrl+@"), Ok(Chord { modifiers: held(true, true, false, false), key: 0x25 }));
    }

    #[test]
    fn the_windows_key_is_refused() {
        assert_eq!(refused("win+r"), "A Mac has no Windows key. App shortcuts use cmd.");
        assert_eq!(refused("windows"), "A Mac has no Windows key. App shortcuts use cmd.");
    }

    #[test]
    fn what_cannot_be_pressed_is_refused() {
        assert_eq!(refused("ctrl+a+c"), "Only one key besides Ctrl, Option, Shift and Cmd: ctrl+a+c");
        assert_eq!(refused("ctrl+shift"), "The key itself is missing: ctrl+shift");
        assert_eq!(refused(""), "Unknown key: ");
        assert_eq!(refused("ctrl++"), "Unknown key: ");
        assert_eq!(refused("insert"), "This keyboard has no such key: insert");
        assert_eq!(refused("é"), "This keyboard has no such key: é");
        assert_eq!(refused("hyper+x"), "Unknown key: hyper");
    }

    #[test]
    fn arrows_and_the_keys_reached_with_fn_carry_their_flags() {
        assert_eq!(extra_flags(0x7E), (true, true));
        assert_eq!(extra_flags(0x73), (false, true));
        assert_eq!(extra_flags(0x60), (false, true));
        assert_eq!(extra_flags(0x00), (false, false));
    }
}
