//! The window server's list of windows, the window a click at a point reaches and the screens.

use objc2::msg_send;
use objc2::runtime::AnyClass;
use objc2_core_foundation::{CFBoolean, CFDictionary, CFNumber, CFRetained, CFString, CFType, CGPoint, CGRect, CGSize};
use objc2_core_graphics::{
    CGDirectDisplayID, CGDisplayBounds, CGDisplayMode, CGDisplayCopyDisplayMode, CGGetActiveDisplayList, CGMainDisplayID, CGWindowListCopyWindowInfo, CGWindowListOption, kCGWindowAlpha, kCGWindowBounds, kCGWindowIsOnscreen,
    kCGWindowLayer, kCGWindowName, kCGWindowNumber, kCGWindowOwnerName, kCGWindowOwnerPID,
};

use super::rules::WindowInfo;
use crate::geometry::Rect;

pub fn own_pid() -> i32 {
    std::process::id() as i32
}

fn list(option: CGWindowListOption, relative_to: u32) -> Vec<WindowInfo> {
    let Some(list) = CGWindowListCopyWindowInfo(option, relative_to) else { return Vec::new() };
    // The window server documents the list as dictionaries keyed by strings.
    let list = unsafe { CFRetained::cast_unchecked::<objc2_core_foundation::CFArray<CFDictionary<CFString, CFType>>>(list) };
    list.iter().filter_map(|entry| read(&entry)).collect()
}

fn read(entry: &CFDictionary<CFString, CFType>) -> Option<WindowInfo> {
    let get = |key: &CFString| entry.get(key);
    let number = |key: &CFString| get(key).and_then(|v| v.downcast_ref::<CFNumber>().and_then(CFNumber::as_f64));
    let text = |key: &CFString| get(key).and_then(|v| v.downcast_ref::<CFString>().map(ToString::to_string));
    let (id, pid, layer) = unsafe { (number(kCGWindowNumber)?, number(kCGWindowOwnerPID)?, number(kCGWindowLayer)?) };
    let bounds = unsafe { get(kCGWindowBounds) }?;
    let bounds = bounds.downcast_ref::<CFDictionary>()?;
    // A bounds dictionary holds numbers under X, Y, Width and Height.
    let bounds = unsafe { &*(bounds as *const CFDictionary).cast::<CFDictionary<CFString, CFType>>() };
    let side = |name: &str| bounds.get(&CFString::from_str(name)).and_then(|v| v.downcast_ref::<CFNumber>().and_then(CFNumber::as_f64));
    let (x, y, width, height) = (side("X")?, side("Y")?, side("Width")?, side("Height")?);
    Some(WindowInfo {
        id: id as u32,
        pid: pid as i32,
        layer: layer as i32,
        bounds: points(CGRect::new(CGPoint::new(x, y), CGSize::new(width, height))),
        alpha: unsafe { number(kCGWindowAlpha) }.unwrap_or(1.0),
        on_screen: unsafe { get(kCGWindowIsOnscreen) }.and_then(|v| v.downcast_ref::<CFBoolean>().map(CFBoolean::as_bool)).unwrap_or(false),
        name: unsafe { text(kCGWindowName) },
        owner: unsafe { text(kCGWindowOwnerName) },
    })
}

pub fn points(r: CGRect) -> Rect {
    let (left, top) = (r.origin.x.round() as i32, r.origin.y.round() as i32);
    Rect::from_edges(left, top, (r.origin.x + r.size.width).round() as i32, (r.origin.y + r.size.height).round() as i32)
}

pub fn cg_rect(r: Rect) -> CGRect {
    CGRect::new(CGPoint::new(r.x.into(), r.y.into()), CGSize::new(r.width.into(), r.height.into()))
}

/// Asked for one window, the window server leaves it out while it is minimized, so the full list
/// is searched before the window counts as closed.
pub fn info(id: u32) -> Option<WindowInfo> {
    list(CGWindowListOption::OptionIncludingWindow, id).into_iter().find(|w| w.id == id).or_else(|| list(CGWindowListOption::OptionAll, 0).into_iter().find(|w| w.id == id))
}

/// On screen, front to back.
pub fn visible() -> Vec<WindowInfo> {
    list(CGWindowListOption::OptionOnScreenOnly | CGWindowListOption::ExcludeDesktopElements, 0)
}

/// The window a click at this point reaches. The window server answers, since the list alone
/// has windows that clicks pass through, such as the Dock's, which spans the whole screen above
/// every app, and the frame KnightSight draws.
pub fn front_at(x: i32, y: i32) -> Option<WindowInfo> {
    let class = AnyClass::get(c"NSWindow")?;
    let at = CGPoint::new(x.into(), main_height() - f64::from(y));
    // A class method that asks the window server and touches no state of AppKit's.
    let hit: isize = unsafe { msg_send![class, windowNumberAtPoint: at, belowWindowWithWindowNumber: 0isize] };
    (hit > 0).then(|| info(hit as u32)).flatten()
}

/// The height of the main display, which AppKit counts its coordinates up from.
pub fn main_height() -> f64 {
    CGDisplayBounds(CGMainDisplayID()).size.height
}

/// The active displays in the system's order.
pub fn displays() -> Vec<CGDirectDisplayID> {
    let mut ids = [0; 16];
    let mut count = 0;
    let listed = unsafe { CGGetActiveDisplayList(ids.len() as u32, ids.as_mut_ptr(), &mut count) };
    if listed.0 != 0 {
        return vec![CGMainDisplayID()];
    }
    ids[..count as usize].to_vec()
}

pub fn display_bounds(id: CGDirectDisplayID) -> Rect {
    points(CGDisplayBounds(id))
}

/// The display that shows most of the area.
pub fn display_for(area: Rect) -> CGDirectDisplayID {
    let overlap = |id: &CGDirectDisplayID| {
        let r = display_bounds(*id).intersect(area);
        i64::from(r.width) * i64::from(r.height)
    };
    displays().into_iter().max_by_key(overlap).filter(|id| overlap(id) > 0).unwrap_or_else(|| CGMainDisplayID())
}

/// Pixels per point on a display, 2 on a Retina screen.
pub fn density(id: CGDirectDisplayID) -> f64 {
    let mode = CGDisplayCopyDisplayMode(id);
    let (pixels, points) = (CGDisplayMode::pixel_width(mode.as_deref()), CGDisplayMode::width(mode.as_deref()));
    if points == 0 { 1.0 } else { pixels as f64 / points as f64 }
}
