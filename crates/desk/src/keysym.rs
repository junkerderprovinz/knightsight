//! Keys and characters as X keysyms, which the X server and the desktop portals both take.

use crate::Refusal;
use crate::chord::{self, Key, Modifier, Named};

pub type Keysym = u32;

pub const SHIFT_L: Keysym = 0xFFE1;
/// AltGr on the layouts that have it.
pub const LEVEL3_SHIFT: Keysym = 0xFE03;
const CONTROL_L: Keysym = 0xFFE3;
const ALT_L: Keysym = 0xFFE9;
const RETURN: Keysym = 0xFF0D;
const TAB: Keysym = 0xFF09;
const F1: Keysym = 0xFFBE;

/// A chord as keysyms: what is held, then the key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chord {
    pub held: Vec<Keysym>,
    pub key: Keysym,
}

pub fn chord(combo: &str) -> Result<Chord, Refusal> {
    let read = chord::read(combo)?;
    let held = read
        .held
        .iter()
        .map(|m| match m {
            Modifier::Control => CONTROL_L,
            Modifier::Alt => ALT_L,
            Modifier::Shift => SHIFT_L,
        })
        .collect();
    let key = match read.key {
        Key::Named(named) => keysym(named),
        Key::Function(number) => F1 + Keysym::from(number) - 1,
        Key::Char(c) => char_keysym(c),
    };
    Ok(Chord { held, key })
}

fn keysym(named: Named) -> Keysym {
    match named {
        Named::Enter => RETURN,
        Named::Tab => TAB,
        Named::Escape => 0xFF1B,
        Named::Space => 0x20,
        Named::Backspace => 0xFF08,
        Named::Delete => 0xFFFF,
        Named::Insert => 0xFF63,
        Named::Home => 0xFF50,
        Named::End => 0xFF57,
        Named::PageUp => 0xFF55,
        Named::PageDown => 0xFF56,
        Named::Up => 0xFF52,
        Named::Down => 0xFF54,
        Named::Left => 0xFF51,
        Named::Right => 0xFF53,
    }
}

/// Latin-1 keeps its own codes as keysyms, everything else has one at 0x1000000 above it.
pub fn char_keysym(c: char) -> Keysym {
    match c {
        '\n' => RETURN,
        '\t' => TAB,
        ' '..='~' | '\u{A0}'..='\u{FF}' => c as Keysym,
        _ => 0x0100_0000 | c as Keysym,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chord_turns_into_keysyms_held_before_the_key() {
        assert_eq!(chord("ctrl+shift+tab"), Ok(Chord { held: vec![CONTROL_L, SHIFT_L], key: TAB }));
        assert_eq!(chord("alt+f4"), Ok(Chord { held: vec![ALT_L], key: 0xFFC1 }));
        assert_eq!(chord("F24").map(|c| c.key), Ok(0xFFD5));
        assert_eq!(chord("ctrl+l").map(|c| c.key), Ok(0x6C));
    }

    #[test]
    fn characters_beyond_latin_one_use_their_unicode_keysym() {
        assert_eq!(char_keysym('a'), 0x61);
        assert_eq!(char_keysym('ä'), 0xE4);
        assert_eq!(char_keysym('€'), 0x0100_20AC);
        assert_eq!(char_keysym('\n'), RETURN);
    }
}
