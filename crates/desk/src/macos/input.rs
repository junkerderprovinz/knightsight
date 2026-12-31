//! Quartz events. Keys go straight to the process that owns the target window, which takes
//! them in the background and leaves the pointer and the front app alone. Clicks, wheel turns
//! and Cmd shortcuts count only as real input, so they enter the system's input stream while
//! the window is held in front. On the own desk they go to the window through [`post`] instead.

use std::thread;
use std::time::Duration;

use objc2_core_foundation::{CFRetained, CGPoint};
use objc2_core_graphics::{CGEvent, CGEventField, CGEventFlags, CGEventSource, CGEventSourceStateID, CGEventTapLocation, CGEventType, CGMouseButton, CGScrollEventUnit, CGWarpMouseCursorPosition};

use super::keys::{self, Chord};
use super::post;
use super::rules::WindowInfo;

#[derive(Debug, Clone, Copy)]
pub enum Route<'a> {
    Process(i32),
    System,
    /// A window that stays in the background.
    Window(&'a WindowInfo),
}

/// The events sent, and whether any went out, since some may reach the window before a refusal.
pub struct Input {
    // A private source carries none of the modifiers the person happens to hold down.
    source: Option<CFRetained<CGEventSource>>,
    pub sent: bool,
}

fn point(x: i32, y: i32) -> CGPoint {
    CGPoint::new(x.into(), y.into())
}

fn pause(millis: u64) {
    thread::sleep(Duration::from_millis(millis));
}

impl Input {
    pub fn new() -> Input {
        Input { source: CGEventSource::new(CGEventSourceStateID::Private), sent: false }
    }

    fn post(&mut self, event: Option<CFRetained<CGEvent>>, route: Route<'_>) {
        let Some(event) = event else { return };
        match route {
            Route::Process(pid) => CGEvent::post_to_pid(pid, Some(&event)),
            Route::System => CGEvent::post(CGEventTapLocation::HIDEventTap, Some(&event)),
            Route::Window(target) => post::send(target, &event),
        }
        self.sent = true;
    }

    fn mouse(&self, kind: CGEventType, at: CGPoint, button: CGMouseButton, clicks: i64) -> Option<CFRetained<CGEvent>> {
        let event = CGEvent::new_mouse_event(self.source.as_deref(), kind, at, button)?;
        CGEvent::set_integer_value_field(Some(&event), CGEventField::MouseEventClickState, clicks);
        Some(event)
    }

    pub fn click(&mut self, (x, y): (i32, i32), right: bool, twice: bool, route: Route<'_>) {
        let at = point(x, y);
        let (button, down, up) = if right {
            (CGMouseButton::Right, CGEventType::RightMouseDown, CGEventType::RightMouseUp)
        } else {
            (CGMouseButton::Left, CGEventType::LeftMouseDown, CGEventType::LeftMouseUp)
        };
        self.post(self.mouse(CGEventType::MouseMoved, at, CGMouseButton::Left, 0), route);
        for n in 1..=if twice { 2 } else { 1 } {
            self.post(self.mouse(down, at, button, n), route);
            pause(30);
            self.post(self.mouse(up, at, button, n), route);
        }
    }

    /// One notch of a wheel moves three lines, as it does on Windows. The wheel turns where the
    /// pointer is.
    pub fn scroll(&mut self, (x, y): (i32, i32), notches: i32, route: Route<'_>) {
        let at = point(x, y);
        self.post(self.mouse(CGEventType::MouseMoved, at, CGMouseButton::Left, 0), route);
        pause(30);
        let wheel = CGEvent::new_scroll_wheel_event2(self.source.as_deref(), CGScrollEventUnit::Line, 1, -3 * notches, 0, 0);
        if let Some(wheel) = &wheel {
            CGEvent::set_location(Some(wheel), at);
        }
        self.post(wheel, route);
    }

    pub fn type_text(&mut self, text: &str, route: Route<'_>) {
        for c in text.chars() {
            match c {
                '\r' => continue,
                '\n' => self.tap(keys::RETURN, route),
                '\t' => self.tap(keys::TAB, route),
                _ => {
                    let mut units = [0u16; 2];
                    let units = c.encode_utf16(&mut units);
                    for down in [true, false] {
                        let event = CGEvent::new_keyboard_event(self.source.as_deref(), 0, down);
                        if let Some(event) = &event {
                            unsafe { CGEvent::keyboard_set_unicode_string(Some(event), units.len() as _, units.as_ptr()) };
                        }
                        self.post(event, route);
                    }
                }
            }
            pause(2);
        }
    }

    fn keyboard(&self, code: u16, down: bool, flags: CGEventFlags) -> Option<CFRetained<CGEvent>> {
        let event = CGEvent::new_keyboard_event(self.source.as_deref(), code, down)?;
        CGEvent::set_flags(Some(&event), flags);
        Some(event)
    }

    fn tap(&mut self, code: u16, route: Route<'_>) {
        self.post(self.keyboard(code, true, CGEventFlags::empty()), route);
        self.post(self.keyboard(code, false, CGEventFlags::empty()), route);
    }

    // A modifier on its own arrives as a change of flags, not as a key press.
    fn modifier(&mut self, code: u16, flags: CGEventFlags, route: Route<'_>) {
        let event = self.keyboard(code, true, flags);
        if let Some(event) = &event {
            CGEvent::set_type(Some(event), CGEventType::FlagsChanged);
        }
        self.post(event, route);
    }

    pub fn press(&mut self, chord: Chord, route: Route<'_>) {
        let m = chord.modifiers;
        let held: Vec<(u16, CGEventFlags)> = [
            (m.control, keys::CONTROL, CGEventFlags::MaskControl),
            (m.option, keys::OPTION, CGEventFlags::MaskAlternate),
            (m.shift, keys::SHIFT, CGEventFlags::MaskShift),
            (m.command, keys::COMMAND, CGEventFlags::MaskCommand),
        ]
        .into_iter()
        .filter(|(on, ..)| *on)
        .map(|(_, code, flag)| (code, flag))
        .collect();
        let mut flags = CGEventFlags::empty();
        for &(code, flag) in &held {
            flags |= flag;
            self.modifier(code, flags, route);
        }
        let mut all = flags;
        let (keypad, function) = keys::extra_flags(chord.key);
        all.set(CGEventFlags::MaskNumericPad, keypad);
        all.set(CGEventFlags::MaskSecondaryFn, function);
        self.post(self.keyboard(chord.key, true, all), route);
        pause(15);
        self.post(self.keyboard(chord.key, false, all), route);
        for &(code, flag) in held.iter().rev() {
            flags.remove(flag);
            self.modifier(code, flags, route);
        }
    }
}

/// Where the person's pointer is.
pub fn pointer() -> CGPoint {
    let event = CGEvent::new(None);
    CGEvent::location(event.as_deref())
}

pub fn warp(to: CGPoint) {
    CGWarpMouseCursorPosition(to);
}
