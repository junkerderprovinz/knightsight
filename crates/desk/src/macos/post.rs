//! Input for a window that stays in the background while the person works in another. It goes to
//! the window's process through SkyLight, the private library of the window server, and carries
//! what a program checks before it counts: the window it is meant for, and beforehand word to
//! that window that it has the keyboard. The recipe follows trycua/cua (MIT).

use std::ffi::{CStr, c_char, c_int, c_void};
use std::ptr;
use std::sync::OnceLock;
use std::thread;
use std::time::Duration;

use objc2_core_foundation::CGPoint;
use objc2_core_graphics::{CGEvent, CGEventType, CGMouseButton};

use super::press::Answer;
use super::rules::{self, WindowInfo};
use super::{ax, windows};
use crate::geometry::Rect;

const LIBRARY: &CStr = c"/System/Library/PrivateFrameworks/SkyLight.framework/SkyLight";
const RTLD_NOW: c_int = 2;
/// Every library the process has loaded.
const RTLD_DEFAULT: *mut c_void = ptr::without_provenance_mut(-2isize as usize);

/// Fields of an event that Quartz has no public name for, or that only SkyLight sets.
const PHASE: u32 = 0;
const SUBTYPE: u32 = 7;
const PROCESS: u32 = 40;
const WINDOW: [u32; 3] = [51, 91, 92];
const GESTURE: u32 = 58;

const TOUCH: i64 = 3;

/// Off every screen and window, so the click there hits nothing.
const NOWHERE: CGPoint = CGPoint { x: -1.0, y: -1.0 };
const FAR: CGPoint = CGPoint { x: -10000.0, y: -10000.0 };

unsafe extern "C" {
    fn dlopen(path: *const c_char, mode: c_int) -> *mut c_void;
    fn dlsym(library: *mut c_void, name: *const c_char) -> *mut c_void;
    fn clock_gettime_nsec_np(clock: c_int) -> u64;
}

const CLOCK_UPTIME_RAW: c_int = 8;

/// The window server's number for a process.
type Serial = [u32; 2];

struct SkyLight {
    post: unsafe extern "C" fn(i32, &CGEvent),
    mark: unsafe extern "C" fn(&CGEvent, u32, i64),
    locate: unsafe extern "C" fn(&CGEvent, CGPoint),
    tell: unsafe extern "C" fn(&Serial, &[u8; 0xF8]) -> c_int,
    serial: unsafe extern "C" fn(i32, &mut Serial) -> c_int,
}

fn skylight() -> Option<&'static SkyLight> {
    static FOUND: OnceLock<Option<SkyLight>> = OnceLock::new();
    FOUND.get_or_init(|| unsafe { SkyLight::find() }).as_ref()
}

impl SkyLight {
    unsafe fn find() -> Option<SkyLight> {
        if unsafe { dlopen(LIBRARY.as_ptr(), RTLD_NOW) }.is_null() {
            return None;
        }
        // Two of them lie in the public frameworks above it.
        let find = |name: &CStr| {
            let found = unsafe { dlsym(RTLD_DEFAULT, name.as_ptr()) };
            (!found.is_null()).then_some(found)
        };
        // The signatures are those of the library, which has no header.
        unsafe {
            Some(SkyLight {
                post: std::mem::transmute::<*mut c_void, unsafe extern "C" fn(i32, &CGEvent)>(find(c"SLEventPostToPid")?),
                mark: std::mem::transmute::<*mut c_void, unsafe extern "C" fn(&CGEvent, u32, i64)>(find(c"SLEventSetIntegerValueField")?),
                locate: std::mem::transmute::<*mut c_void, unsafe extern "C" fn(&CGEvent, CGPoint)>(find(c"CGEventSetWindowLocation")?),
                tell: std::mem::transmute::<*mut c_void, unsafe extern "C" fn(&Serial, &[u8; 0xF8]) -> c_int>(find(c"SLPSPostEventRecordTo")?),
                serial: std::mem::transmute::<*mut c_void, unsafe extern "C" fn(i32, &mut Serial) -> c_int>(find(c"GetProcessForPID")?),
            })
        }
    }

    fn post(&self, target: &WindowInfo, event: &CGEvent) {
        CGEvent::set_timestamp(Some(event), unsafe { clock_gettime_nsec_np(CLOCK_UPTIME_RAW) });
        unsafe {
            (self.mark)(event, PROCESS, target.pid.into());
            (self.post)(target.pid, event);
        }
    }

    fn aim(&self, target: &WindowInfo, event: &CGEvent, inside: CGPoint) {
        unsafe {
            (self.locate)(event, inside);
            for field in WINDOW {
                (self.mark)(event, field, target.id.into());
            }
        }
    }

    fn mouse(&self, target: &WindowInfo, event: &CGEvent, inside: CGPoint, phase: i64) {
        self.aim(target, event, inside);
        unsafe {
            (self.mark)(event, PHASE, phase);
            (self.mark)(event, SUBTYPE, TOUCH);
            (self.mark)(event, GESTURE, 1);
        }
        self.post(target, event);
    }

    /// Tells the process that its window has the keyboard, without bringing it to the front.
    fn focus(&self, target: &WindowInfo) {
        let mut serial = Serial::default();
        if unsafe { (self.serial)(target.pid, &mut serial) } != 0 {
            return;
        }
        for kind in [0x0D, 1, 2] {
            let mut record = [0u8; 0xF8];
            record[4] = 0xF8;
            record[8] = kind;
            record[0x3C..0x40].copy_from_slice(&target.id.to_ne_bytes());
            if kind == 0x0D {
                record[0x8A] = 1;
            } else {
                record[0x3A] = 0x10;
                record[0x20..0x30].fill(0xFF);
            }
            unsafe { (self.tell)(&serial, &record) };
        }
    }
}

fn pause(millis: u64) {
    thread::sleep(Duration::from_millis(millis));
}

/// Whether this macOS still has everything input in the background needs.
pub fn works_in_background() -> bool {
    skylight().is_some()
}

/// Sends an event to a window in the background. A mouse event lands where its location lies.
pub fn send(target: &WindowInfo, event: &CGEvent) {
    let Some(library) = skylight() else { return };
    let at = CGEvent::location(Some(event));
    let inside = CGPoint::new(at.x - f64::from(target.bounds.x), at.y - f64::from(target.bounds.y));
    match CGEvent::r#type(Some(event)) {
        CGEventType::KeyDown | CGEventType::KeyUp | CGEventType::FlagsChanged => library.post(target, event),
        CGEventType::ScrollWheel => {
            library.aim(target, event, inside);
            library.post(target, event);
        }
        CGEventType::MouseMoved => library.mouse(target, event, inside, 2),
        _ => library.mouse(target, event, inside, 3),
    }
}

/// Gives a window the keyboard while it stays in the background. Browsers take the first click
/// only after one that hit nothing, so that goes along.
pub fn focus(target: &WindowInfo) {
    let Some(library) = skylight() else { return };
    library.focus(target);
    pause(100);
    for (kind, phase) in [(CGEventType::LeftMouseDown, 1), (CGEventType::LeftMouseUp, 2)] {
        if let Some(event) = CGEvent::new_mouse_event(None, kind, NOWHERE, CGMouseButton::Left) {
            library.mouse(target, &event, FAR, phase);
        }
        pause(1);
    }
    pause(100);
}

/// The person's mouse and keyboard on a screen of the assistant's own.
pub struct Hands {
    display: u32,
    /// Has the keyboard.
    focused: Option<WindowInfo>,
    /// Was under the pointer as a button went down, and gets what follows until it is let go.
    held: Option<WindowInfo>,
}

impl Hands {
    pub fn on(display: u32) -> Hands {
        Hands { display, focused: None, held: None }
    }

    fn area(&self) -> Rect {
        windows::display_bounds(self.display)
    }

    /// Hands on an event the person made elsewhere. `at` is the point on the screen a mouse event
    /// belongs to.
    pub fn pass(&mut self, event: &CGEvent, at: Option<(i32, i32)>) {
        let kind = CGEvent::r#type(Some(event));
        let area = self.area();
        let Some((x, y)) = at.map(|(x, y)| (area.x + x, area.y + y)) else {
            if let Some(target) = self.focused.clone().or_else(|| self.front()) {
                self.give(&target);
                send(&target, event);
            }
            return;
        };
        let Some(target) = self.held.clone().or_else(|| self.at(x, y)) else { return };
        match kind {
            CGEventType::LeftMouseDown | CGEventType::RightMouseDown | CGEventType::OtherMouseDown => {
                // A menu is no window that takes the keyboard, and would close.
                if target.layer == 0 {
                    self.give(&target);
                } else if ax::choose(&target, (x, y)) != Answer::Untouched {
                    return;
                }
                self.held = Some(target.clone());
            }
            // Without a button held, the choice in a menu took the press.
            CGEventType::LeftMouseUp | CGEventType::RightMouseUp | CGEventType::OtherMouseUp if self.held.take().is_none() => return,
            _ => {}
        }
        CGEvent::set_location(Some(event), CGPoint::new(x.into(), y.into()));
        send(&target, event);
    }

    fn give(&mut self, target: &WindowInfo) {
        if self.focused.as_ref().is_none_or(|now| now.id != target.id) {
            focus(target);
            self.focused = Some(target.clone());
        }
    }

    /// The program window in front. The menu bar and the Dock are none.
    fn front(&self) -> Option<WindowInfo> {
        let area = self.area();
        windows::visible().into_iter().find(|w| w.is_shareable(windows::own_pid()) && !w.bounds.intersect(area).is_empty())
    }

    fn at(&self, x: i32, y: i32) -> Option<WindowInfo> {
        let visible = windows::visible();
        let programs: Vec<i32> = visible.iter().filter(|w| w.is_shareable(windows::own_pid())).map(|w| w.pid).collect();
        rules::own_at(&visible, |pid| programs.contains(&pid), x, y).cloned()
    }
}
