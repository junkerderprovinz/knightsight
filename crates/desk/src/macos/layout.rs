//! The keyboard layout the person has chosen, asked through the text input services.

use std::ffi::c_void;

use dispatch2::run_on_main;

use super::keys::{self, Layout, Modifiers};

#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    fn TISCopyCurrentKeyboardLayoutInputSource() -> *mut c_void;
    fn TISGetInputSourceProperty(source: *mut c_void, key: *const c_void) -> *const c_void;
    static kTISPropertyUnicodeKeyLayoutData: *const c_void;
    fn UCKeyTranslate(layout: *const u8, code: u16, action: u16, modifiers: u32, keyboard: u32, options: u32, dead: *mut u32, longest: usize, length: *mut usize, chars: *mut u16) -> i32;
    fn LMGetKbdType() -> u8;
    fn CFDataGetBytePtr(data: *const c_void) -> *const u8;
    fn CFRelease(object: *const c_void);
}

const KEY_DOWN: u16 = 0;
const NO_DEAD_KEYS: u32 = 1;
/// Shift and Option as UCKeyTranslate counts them: Carbon's modifier bits shifted down by 8.
const SHIFT: u32 = 0x02;
const OPTION: u32 = 0x08;

pub struct SystemLayout;

impl Layout for SystemLayout {
    // The text input services answer on the main thread only.
    fn key(&self, c: char) -> Option<(u16, Modifiers)> {
        run_on_main(move |_| look_up(c))
    }
}

fn look_up(wanted: char) -> Option<(u16, Modifiers)> {
    let source = unsafe { TISCopyCurrentKeyboardLayoutInputSource() };
    if source.is_null() {
        return None;
    }
    let data = unsafe { TISGetInputSourceProperty(source, kTISPropertyUnicodeKeyLayoutData) };
    let found = (!data.is_null()).then(|| search(unsafe { CFDataGetBytePtr(data) }, wanted)).flatten();
    unsafe { CFRelease(source) };
    found
}

fn search(layout: *const u8, wanted: char) -> Option<(u16, Modifiers)> {
    let keyboard = u32::from(unsafe { LMGetKbdType() });
    let tries = [(0, Modifiers::default()), (SHIFT, Modifiers::SHIFT), (OPTION, Modifiers::OPTION), (SHIFT | OPTION, Modifiers { shift: true, option: true, ..Modifiers::default() })];
    for (state, modifiers) in tries {
        // The typing keys, which come before the keypad and the function keys.
        for code in (0..=0x32).filter(|&code| code != keys::RETURN && code != keys::TAB) {
            let mut dead = 0;
            let mut length = 0;
            let mut chars = [0u16; 4];
            let status = unsafe { UCKeyTranslate(layout, code, KEY_DOWN, state, keyboard, NO_DEAD_KEYS, &mut dead, chars.len(), &mut length, chars.as_mut_ptr()) };
            if status == 0 && char::decode_utf16(chars[..length].iter().copied()).collect::<Result<String, _>>().is_ok_and(|typed| typed.chars().eq([wanted])) {
                return Some((code, modifiers));
            }
        }
    }
    None
}
