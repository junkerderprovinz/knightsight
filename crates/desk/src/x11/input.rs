//! Real input through XTEST. It lands where the pointer and the focus are, so the desk brings
//! the window to the front before any of it goes out.

use std::thread;
use std::time::Duration;

use x11rb::connection::Connection;
use x11rb::protocol::xproto::{BUTTON_PRESS_EVENT, BUTTON_RELEASE_EVENT, ConnectionExt as _, KEY_PRESS_EVENT, KEY_RELEASE_EVENT, Keycode, Keysym, MOTION_NOTIFY_EVENT};
use x11rb::protocol::xtest::ConnectionExt as _;
use x11rb::{CURRENT_TIME, NONE};

use super::display::X;
use crate::Refusal;
use crate::chord::{self, Key, Modifier, Named};

const SHIFT_L: Keysym = 0xFFE1;
const CONTROL_L: Keysym = 0xFFE3;
const ALT_L: Keysym = 0xFFE9;
const RETURN: Keysym = 0xFF0D;
const TAB: Keysym = 0xFF09;
const F1: Keysym = 0xFFBE;

/// A chord as keysyms: what is held, then the key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Chord {
    pub held: Vec<Keysym>,
    pub key: Keysym,
}

pub(crate) fn chord(combo: &str) -> Result<Chord, Refusal> {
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
pub(crate) fn char_keysym(c: char) -> Keysym {
    match c {
        '\n' => RETURN,
        '\t' => TAB,
        ' '..='~' | '\u{A0}'..='\u{FF}' => c as Keysym,
        _ => 0x0100_0000 | c as Keysym,
    }
}

/// The keyboard's mapping as the input started, and the spare key borrowed for characters it
/// lacks. Dropping it gives the key back.
pub(crate) struct Input<'x> {
    x: &'x X,
    first: Keycode,
    per: usize,
    keysyms: Vec<Keysym>,
    spare: Option<Keycode>,
    /// Whether any input went out, so a refusal after it can say some of it may have arrived.
    pub sent: bool,
}

impl<'x> Input<'x> {
    pub fn new(x: &'x X) -> Self {
        let setup = x.conn.setup();
        let (first, last) = (setup.min_keycode, setup.max_keycode);
        let mapping = x.conn.get_keyboard_mapping(first, last - first + 1).ok().and_then(|c| c.reply().ok());
        let (per, keysyms) = mapping.map_or((1, Vec::new()), |m| (usize::from(m.keysyms_per_keycode.max(1)), m.keysyms));
        Input { x, first, per, keysyms, spare: None, sent: false }
    }

    pub fn move_to(&mut self, px: i32, py: i32) {
        self.fake(MOTION_NOTIFY_EVENT, 0, px, py);
        let _ = self.x.conn.flush();
    }

    pub fn click(&mut self, button: u8, times: u32) {
        for _ in 0..times {
            self.fake(BUTTON_PRESS_EVENT, button, 0, 0);
            self.pause(30);
            self.fake(BUTTON_RELEASE_EVENT, button, 0, 0);
            self.pause(30);
        }
    }

    pub fn type_text(&mut self, text: &str) -> Result<(), Refusal> {
        for c in text.chars().filter(|&c| c != '\r') {
            self.stroke(&[], char_keysym(c))?;
        }
        Ok(())
    }

    pub fn press(&mut self, chord: &Chord) -> Result<(), Refusal> {
        self.stroke(&chord.held, chord.key)
    }

    fn stroke(&mut self, held: &[Keysym], key: Keysym) -> Result<(), Refusal> {
        let (code, shift) = self.code(key)?;
        let mut modifiers = held.iter().map(|&m| self.code(m).map(|(code, _)| code)).collect::<Result<Vec<_>, _>>()?;
        if shift && !held.contains(&SHIFT_L) {
            modifiers.push(self.code(SHIFT_L)?.0);
        }
        for &m in &modifiers {
            self.fake(KEY_PRESS_EVENT, m, 0, 0);
        }
        self.fake(KEY_PRESS_EVENT, code, 0, 0);
        self.fake(KEY_RELEASE_EVENT, code, 0, 0);
        for &m in modifiers.iter().rev() {
            self.fake(KEY_RELEASE_EVENT, m, 0, 0);
        }
        self.x.sync();
        thread::sleep(Duration::from_millis(10));
        Ok(())
    }

    /// The key for a keysym and whether it needs Shift. A keysym the layout lacks goes onto a
    /// spare key for the moment, the way xdotool does it.
    fn code(&mut self, keysym: Keysym) -> Result<(Keycode, bool), Refusal> {
        if let Some(found) = find(&self.keysyms, self.per, keysym) {
            return Ok((self.first + found.0, found.1));
        }
        let spare = match self.spare {
            Some(spare) => spare,
            None => {
                let free = spare(&self.keysyms, self.per).ok_or_else(|| Refusal::new("This keyboard has no free key to type that character with."))?;
                self.first + free
            }
        };
        self.spare = Some(spare);
        let _ = self.x.conn.change_keyboard_mapping(1, spare, 2, &[keysym, keysym]);
        self.x.sync();
        // Programs read the new mapping when they hear of it, which takes a moment.
        thread::sleep(Duration::from_millis(50));
        Ok((spare, false))
    }

    fn fake(&mut self, kind: u8, detail: u8, px: i32, py: i32) {
        if self.x.conn.xtest_fake_input(kind, detail, CURRENT_TIME, if kind == MOTION_NOTIFY_EVENT { self.x.root } else { NONE }, px as i16, py as i16, 0).is_ok() {
            self.sent = true;
        }
    }

    fn pause(&self, ms: u64) {
        let _ = self.x.conn.flush();
        thread::sleep(Duration::from_millis(ms));
    }
}

impl Drop for Input<'_> {
    fn drop(&mut self) {
        if let Some(spare) = self.spare {
            let _ = self.x.conn.change_keyboard_mapping(1, spare, 2, &[0, 0]);
            self.x.sync();
        }
    }
}

// The keycode's offset from the first and whether the keysym sits on its Shift level.
fn find(keysyms: &[Keysym], per: usize, wanted: Keysym) -> Option<(u8, bool)> {
    keysyms.chunks(per).enumerate().find_map(|(i, levels)| match levels {
        [plain, ..] if *plain == wanted => Some((i as u8, false)),
        [_, shifted, ..] if *shifted == wanted => Some((i as u8, true)),
        _ => None,
    })
}

// The highest key without any keysym.
fn spare(keysyms: &[Keysym], per: usize) -> Option<u8> {
    keysyms.chunks(per).rposition(|levels| levels.iter().all(|&k| k == 0)).map(|i| i as u8)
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

    #[test]
    fn a_keysym_is_found_on_its_plain_or_shift_level() {
        let keysyms = [0x61, 0x41, 0, 0, 0x31, 0x21, 0, 0, 0, 0, 0, 0];
        assert_eq!(find(&keysyms, 4, 0x61), Some((0, false)));
        assert_eq!(find(&keysyms, 4, 0x21), Some((1, true)));
        assert_eq!(find(&keysyms, 4, 0x62), None);
        assert_eq!(spare(&keysyms, 4), Some(2));
        assert_eq!(spare(&keysyms[..8], 4), None);
    }
}
