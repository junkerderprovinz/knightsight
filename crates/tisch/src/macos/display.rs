//! A screen without a monitor, from the private classes of CoreGraphics that screen sharing and
//! display adapters use. It lasts for as long as its object lives.

use std::ffi::CStr;
use std::ptr;
use std::thread;
use std::time::{Duration, Instant};

use dispatch2::{DispatchQueue, DispatchQueueGlobalPriority, GlobalQueueIdentifier};
use knightsight_desk::geometry::Rect;
use objc2::rc::{Allocated, Retained};
use objc2::runtime::{AnyClass, AnyObject};
use objc2::msg_send;
use objc2_core_foundation::{CGPoint, CGSize};
use objc2_core_graphics::{CGBeginDisplayConfiguration, CGCompleteDisplayConfiguration, CGConfigureDisplayMirrorOfDisplay, CGConfigureDisplayOrigin, CGConfigureOption, CGDisplayBounds, CGError, CGMainDisplayID};
use objc2_foundation::{NSArray, NSString};

use crate::setup::Size;

const DISPLAY: &CStr = c"CGVirtualDisplay";
const DESCRIPTOR: &CStr = c"CGVirtualDisplayDescriptor";
const SETTINGS: &CStr = c"CGVirtualDisplaySettings";
const MODE: &CStr = c"CGVirtualDisplayMode";

/// Told to the system as the maker of the screen, "KS".
const VENDOR: u32 = 0x4B53;

/// How long the system may take to bring the screen up or to move it.
const PATIENCE: Duration = Duration::from_secs(5);

pub fn is_supported() -> bool {
    [DISPLAY, DESCRIPTOR, SETTINGS, MODE].into_iter().all(|name| AnyClass::get(name).is_some())
}

pub struct Display {
    pub id: u32,
    _object: Retained<AnyObject>,
}

impl Display {
    /// Brings up a screen that touches the main one only at its lower right corner, where the
    /// person's pointer does not slip over.
    pub fn new(name: &str, size: Size) -> Option<Display> {
        let object = create(name, size)?;
        let id: u32 = unsafe { msg_send![&*object, displayID] };
        let main = CGDisplayBounds(CGMainDisplayID()).size;
        let corner = (main.width as i32, main.height as i32);
        wait(|| !area(id).is_empty())?;
        arrange(id, corner)?;
        wait(|| (area(id).x, area(id).y) == corner && area(id).width == size.width as i32)?;
        Some(Display { id, _object: object })
    }
}

pub fn area(id: u32) -> Rect {
    let bounds = CGDisplayBounds(id);
    Rect::new(bounds.origin.x as i32, bounds.origin.y as i32, bounds.size.width as i32, bounds.size.height as i32)
}

fn create(name: &str, size: Size) -> Option<Retained<AnyObject>> {
    let queue = DispatchQueue::global_queue(GlobalQueueIdentifier::Priority(DispatchQueueGlobalPriority::Default));
    // The properties and initializers of the classes, as their headers in the runtime have them.
    unsafe {
        let descriptor: Retained<AnyObject> = msg_send![AnyClass::get(DESCRIPTOR)?, new];
        let _: () = msg_send![&*descriptor, setName: &*NSString::from_str(name)];
        let _: () = msg_send![&*descriptor, setVendorID: VENDOR];
        let _: () = msg_send![&*descriptor, setProductID: 1u32];
        let _: () = msg_send![&*descriptor, setSerialNum: 1u32];
        let _: () = msg_send![&*descriptor, setMaxPixelsWide: size.width];
        let _: () = msg_send![&*descriptor, setMaxPixelsHigh: size.height];
        // About 96 pixels per inch, so programs draw at their usual size.
        let _: () = msg_send![&*descriptor, setSizeInMillimeters: CGSize::new(f64::from(size.width) * 0.26, f64::from(size.height) * 0.26)];
        // The colours of sRGB.
        let _: () = msg_send![&*descriptor, setRedPrimary: CGPoint::new(0.64, 0.33)];
        let _: () = msg_send![&*descriptor, setGreenPrimary: CGPoint::new(0.30, 0.60)];
        let _: () = msg_send![&*descriptor, setBluePrimary: CGPoint::new(0.15, 0.06)];
        let _: () = msg_send![&*descriptor, setWhitePoint: CGPoint::new(0.3127, 0.3290)];
        let _: () = msg_send![&*descriptor, setQueue: &*queue];

        let display: Allocated<AnyObject> = msg_send![AnyClass::get(DISPLAY)?, alloc];
        let display: Option<Retained<AnyObject>> = msg_send![display, initWithDescriptor: &*descriptor];
        let display = display?;

        let mode: Allocated<AnyObject> = msg_send![AnyClass::get(MODE)?, alloc];
        let mode: Option<Retained<AnyObject>> = msg_send![mode, initWithWidth: size.width, height: size.height, refreshRate: 60.0f64];
        let settings: Retained<AnyObject> = msg_send![AnyClass::get(SETTINGS)?, new];
        let _: () = msg_send![&*settings, setHiDPI: 0u32];
        let _: () = msg_send![&*settings, setModes: &*NSArray::from_retained_slice(&[mode?])];
        let applied: bool = msg_send![&*display, applySettings: &*settings];
        applied.then_some(display)
    }
}

fn arrange(id: u32, (x, y): (i32, i32)) -> Option<()> {
    let mut config = ptr::null_mut();
    let done = unsafe {
        if CGBeginDisplayConfiguration(&mut config) != CGError::Success {
            return None;
        }
        // A new screen may come up as a mirror of the main one.
        CGConfigureDisplayMirrorOfDisplay(config, id, 0);
        CGConfigureDisplayOrigin(config, id, x, y);
        CGCompleteDisplayConfiguration(config, CGConfigureOption::ForSession)
    };
    (done == CGError::Success).then_some(())
}

fn wait(ready: impl Fn() -> bool) -> Option<()> {
    let until = Instant::now() + PATIENCE;
    while !ready() {
        if Instant::now() > until {
            return None;
        }
        thread::sleep(Duration::from_millis(20));
    }
    Some(())
}
