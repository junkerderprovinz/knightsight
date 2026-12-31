//! Input for the shared window. Posted messages reach it while it stays in the background and
//! the person keeps mouse and keyboard; real input through SendInput is for windows that only
//! listen to that, and needs the window in front.

use std::thread;
use std::time::Duration;

use windows::Win32::Foundation::{E_ACCESSDENIED, HWND, LPARAM, POINT, WPARAM};
use windows::Win32::System::SystemServices::{MK_LBUTTON, MK_RBUTTON};
use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

use super::keys::{self, ALT, CONTROL, Chord, RETURN, TAB};
use super::window;
use crate::Refusal;

const WHEEL_NOTCH: i32 = 120;

/// Keeps count of whether any input went out, so a refusal that comes after can say some of it
/// may have arrived.
#[derive(Debug, Default)]
pub(crate) struct Input {
    pub sent: bool,
}

pub(crate) fn chord(combo: &str) -> Result<Chord, Refusal> {
    keys::parse(combo, |c| {
        let mut unit = [0u16; 2];
        c.encode_utf16(&mut unit);
        let scan = unsafe { VkKeyScanW(unit[0]) };
        (scan != -1).then_some(scan as u16)
    })
}

fn key(vk: u16, scan: u16, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    let extended = if keys::is_extended(vk) { KEYEVENTF_EXTENDEDKEY } else { KEYBD_EVENT_FLAGS(0) };
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(vk), wScan: scan, dwFlags: flags | extended, time: 0, dwExtraInfo: 0 } },
    }
}

fn mouse(flags: MOUSE_EVENT_FLAGS, data: i32) -> INPUT {
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 { mi: MOUSEINPUT { dx: 0, dy: 0, mouseData: data as u32, dwFlags: flags, time: 0, dwExtraInfo: 0 } },
    }
}

/// A point as a message's lParam packs it.
pub(crate) fn packed(x: i32, y: i32) -> isize {
    (((y as u16 as u32) << 16) | x as u16 as u32) as isize
}

/// The wParam of a wheel message: the distance in its high word, down counting negative.
pub(crate) fn wheel_distance(notches: i32) -> usize {
    ((-notches * WHEEL_NOTCH) as i16 as u16 as usize) << 16
}

/// One wheel message per notch. Programs cap how far a single message scrolls, at about
/// fourteen notches, so a long scroll in one message stops short.
pub(crate) fn wheel_steps(notches: i32) -> impl Iterator<Item = usize> {
    std::iter::repeat_n(wheel_distance(notches.signum()), notches.unsigned_abs() as usize)
}

/// The lParam of a posted key: repeat count, scan code, extended flag and the Alt context.
pub(crate) fn key_info(vk: u16, scan: u32, alt: bool) -> u32 {
    let mut info = 1 | (scan << 16);
    if keys::is_extended(vk) {
        info |= 1 << 24;
    }
    if alt {
        info |= 1 << 29;
    }
    info
}

/// The left-hand key a modifier stands for in a keyboard state.
fn left_hand(modifier: u16) -> usize {
    match modifier {
        CONTROL => VK_LCONTROL.0 as usize,
        ALT => VK_LMENU.0 as usize,
        _ => VK_LSHIFT.0 as usize,
    }
}

impl Input {
    fn send(&mut self, inputs: &[INPUT]) {
        if unsafe { SendInput(inputs, size_of::<INPUT>() as i32) } > 0 {
            self.sent = true;
        }
    }

    fn post(&mut self, target: HWND, message: u32, w: usize, l: isize) -> Result<(), Refusal> {
        match unsafe { PostMessageW(Some(target), message, WPARAM(w), LPARAM(l)) } {
            Ok(()) => {
                self.sent = true;
                Ok(())
            }
            Err(e) if e.code() == E_ACCESSDENIED => Err(Refusal::new("The window runs as administrator and takes no input from here.")),
            Err(_) => Err(Refusal::new("The window takes no input right now.")),
        }
    }

    pub(crate) fn click(&mut self, x: i32, y: i32, right: bool, double: bool) {
        window::put_cursor(POINT { x, y });
        let (down, up) = if right { (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP) } else { (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP) };
        let once = [mouse(down, 0), mouse(up, 0)];
        if double { self.send(&[once, once].concat()) } else { self.send(&once) }
    }

    pub(crate) fn scroll(&mut self, x: i32, y: i32, notches: i32) {
        window::put_cursor(POINT { x, y });
        let step = mouse(MOUSEEVENTF_WHEEL, -notches.signum() * WHEEL_NOTCH);
        self.send(&vec![step; notches.unsigned_abs() as usize]);
    }

    pub(crate) fn type_text(&mut self, text: &str) {
        let mut inputs = Vec::new();
        for unit in text.encode_utf16() {
            match unit {
                0x0D => {}
                0x0A | 0x09 => {
                    let vk = if unit == 0x0A { RETURN } else { TAB };
                    inputs.extend([key(vk, 0, KEYBD_EVENT_FLAGS(0)), key(vk, 0, KEYEVENTF_KEYUP)]);
                }
                _ => inputs.extend([key(0, unit, KEYEVENTF_UNICODE), key(0, unit, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP)]),
            }
        }
        self.send(&inputs);
    }

    pub(crate) fn press(&mut self, chord: &Chord) {
        let mut inputs: Vec<INPUT> = chord.held.iter().map(|&m| key(m, 0, KEYBD_EVENT_FLAGS(0))).collect();
        inputs.extend([key(chord.key, 0, KEYBD_EVENT_FLAGS(0)), key(chord.key, 0, KEYEVENTF_KEYUP)]);
        inputs.extend(chord.held.iter().rev().map(|&m| key(m, 0, KEYEVENTF_KEYUP)));
        self.send(&inputs);
    }

    pub(crate) fn post_click(&mut self, target: HWND, x: i32, y: i32, right: bool, double: bool) -> Result<(), Refusal> {
        let client = window::to_client(target, x, y);
        let spot = packed(client.x, client.y);
        let (held, down, up, again) = if right {
            (MK_RBUTTON.0 as usize, WM_RBUTTONDOWN, WM_RBUTTONUP, WM_RBUTTONDBLCLK)
        } else {
            (MK_LBUTTON.0 as usize, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_LBUTTONDBLCLK)
        };
        self.post(target, WM_MOUSEMOVE, 0, spot)?;
        self.post(target, down, held, spot)?;
        thread::sleep(Duration::from_millis(30));
        self.post(target, up, 0, spot)?;
        if double {
            thread::sleep(Duration::from_millis(30));
            self.post(target, again, held, spot)?;
            self.post(target, up, 0, spot)?;
        }
        Ok(())
    }

    /// Clicks a button wherever the pointer is and whatever lies over it.
    pub(crate) fn post_button_click(&mut self, button: HWND, clicks: u32) -> Result<(), Refusal> {
        for _ in 0..clicks {
            self.post(button, BM_CLICK, 0, 0)?;
        }
        Ok(())
    }

    /// A wheel message counts in screen coordinates, unlike the clicks.
    pub(crate) fn post_wheel(&mut self, target: HWND, x: i32, y: i32, notches: i32) -> Result<(), Refusal> {
        for distance in wheel_steps(notches) {
            self.post(target, WM_MOUSEWHEEL, distance, packed(x, y))?;
            thread::sleep(Duration::from_millis(5));
        }
        Ok(())
    }

    pub(crate) fn post_text(&mut self, target: HWND, text: &str) -> Result<(), Refusal> {
        for unit in text.encode_utf16() {
            match unit {
                0x0D => continue,
                0x0A => self.post_key(target, RETURN, false)?,
                0x09 => self.post_key(target, TAB, false)?,
                _ => self.post(target, WM_CHAR, usize::from(unit), 1)?,
            }
            thread::sleep(Duration::from_millis(2));
        }
        Ok(())
    }

    /// The application's message loop turns the key into its character by itself.
    pub(crate) fn post_key(&mut self, target: HWND, vk: u16, alt: bool) -> Result<(), Refusal> {
        let info = key_info(vk, unsafe { MapVirtualKeyW(u32::from(vk), MAPVK_VK_TO_VSC) }, alt);
        let (down, up) = if alt { (WM_SYSKEYDOWN, WM_SYSKEYUP) } else { (WM_KEYDOWN, WM_KEYUP) };
        self.post(target, down, usize::from(vk), info as isize)?;
        thread::sleep(Duration::from_millis(15));
        self.post(target, up, usize::from(vk), (info | 0xC000_0000) as isize)
    }

    /// An application reads the modifiers from its own thread's keyboard state. This sets that
    /// state alone, so the person's keyboard stays out of it.
    pub(crate) fn post_chord(&mut self, root: HWND, target: HWND, chord: &Chord) -> Result<(), Refusal> {
        if chord.held.is_empty() {
            return self.post_key(target, chord.key, false);
        }
        let (me, them) = unsafe { (GetCurrentThreadId(), GetWindowThreadProcessId(root, None)) };
        if !unsafe { AttachThreadInput(me, them, true) }.as_bool() {
            return Err(Refusal::new("The window takes no input right now."));
        }
        let mut state = [0u8; 256];
        let _ = unsafe { GetKeyboardState(&mut state) };
        let before = state;
        for &m in &chord.held {
            state[usize::from(m)] = 0x80;
            state[left_hand(m)] = 0x80;
        }
        let _ = unsafe { SetKeyboardState(&state) };
        let posted = self.post_key(target, chord.key, chord.held.contains(&ALT));
        if posted.is_ok() {
            // The application reads the state once it gets to the message, a little after the post.
            thread::sleep(Duration::from_millis(100));
        }
        unsafe {
            let _ = SetKeyboardState(&before);
            let _ = AttachThreadInput(me, them, false);
        }
        posted
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::win32::keys::SHIFT;

    #[test]
    fn a_point_packs_into_the_low_and_high_word() {
        assert_eq!(packed(10, 20), 0x0014_000A);
        assert_eq!(packed(-1, 2), 0x0002_FFFF);
    }

    #[test]
    fn scrolling_down_turns_the_wheel_back() {
        assert_eq!(wheel_distance(1), 0xFF88_0000);
        assert_eq!(wheel_distance(-2), 0x00F0_0000);
    }

    #[test]
    fn a_long_scroll_goes_out_one_notch_at_a_time() {
        let steps: Vec<usize> = wheel_steps(30).collect();
        assert_eq!(steps.len(), 30);
        assert!(steps.iter().all(|&step| step == wheel_distance(1)));
        assert_eq!(wheel_steps(-3).collect::<Vec<_>>(), [wheel_distance(-1); 3]);
        assert_eq!(wheel_steps(0).count(), 0);
    }

    #[test]
    fn a_posted_key_carries_its_scan_code_and_flags() {
        assert_eq!(key_info(0x41, 0x1E, false), 0x001E_0001);
        assert_eq!(key_info(0x26, 0x48, false), 0x0148_0001);
        assert_eq!(key_info(0x73, 0x3E, true), 0x203E_0001);
    }

    #[test]
    fn modifiers_set_their_left_hand_keys_too() {
        assert_eq!(left_hand(CONTROL), 0xA2);
        assert_eq!(left_hand(ALT), 0xA4);
        assert_eq!(left_hand(SHIFT), 0xA0);
    }
}
