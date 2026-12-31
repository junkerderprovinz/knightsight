//! Accessibility: the windows of an app, their trees of elements, and the calls that press a
//! control, raise a window, bring an app to the front or bring a minimized window back.

use std::ffi::c_void;
use std::iter;
use std::ptr::{self, NonNull};
use std::time::{Duration, Instant};

use objc2_app_kit::{NSApplicationActivationOptions, NSRunningApplication};
use objc2_application_services::{AXCopyMultipleAttributeOptions, AXError, AXIsProcessTrusted, AXObserver, AXUIElement, AXValue, AXValueType};
use objc2_core_foundation::{CFArray, CFBoolean, CFRetained, CFRunLoop, CFRunLoopSource, CFString, CFType, CGPoint, CGSize, Type, kCFRunLoopDefaultMode};

use super::press::{self, Answer};
use super::roles::{self, Node};
use super::rules::{self, WindowInfo};
use super::windows;
use crate::geometry::Rect;
use crate::marking::Part;

/// The deepest a walk goes, well below anything an app nests.
const DEEPEST: usize = 40;

pub fn trusted() -> bool {
    unsafe { AXIsProcessTrusted() }
}

fn app(pid: i32) -> CFRetained<AXUIElement> {
    unsafe { AXUIElement::new_application(pid) }
}

fn attribute(element: &AXUIElement, name: &str) -> Option<CFRetained<CFType>> {
    let mut value: *const CFType = ptr::null();
    let error = unsafe { element.copy_attribute_value(&CFString::from_str(name), NonNull::from(&mut value)) };
    let value = NonNull::new(value.cast_mut()).filter(|_| error == AXError::Success)?;
    Some(unsafe { CFRetained::from_raw(value) })
}

fn set(element: &AXUIElement, name: &str, value: bool) -> bool {
    unsafe { element.set_attribute_value(&CFString::from_str(name), CFBoolean::new(value)) == AXError::Success }
}

fn text(value: &CFType) -> Option<String> {
    value.downcast_ref::<CFString>().map(ToString::to_string)
}

fn flag(value: &CFType) -> Option<bool> {
    value.downcast_ref::<CFBoolean>().map(CFBoolean::as_bool)
}

/// Accessibility hands out arrays of objects.
fn objects(list: &CFArray) -> &CFArray<CFType> {
    unsafe { &*(list as *const CFArray).cast::<CFArray<CFType>>() }
}

fn elements(value: &CFType) -> Vec<CFRetained<AXUIElement>> {
    let Some(list) = value.downcast_ref::<CFArray>() else { return Vec::new() };
    objects(list).iter().filter_map(|e| e.downcast::<AXUIElement>().ok()).collect()
}

fn unpack<T: Default>(value: &CFType, kind: AXValueType) -> Option<T> {
    let value = value.downcast_ref::<AXValue>()?;
    let mut out = T::default();
    unsafe { value.value(kind, NonNull::from(&mut out).cast()) }.then_some(out)
}

/// Position and size, in points from the top left corner of the main display.
fn frame(position: &CFType, size: &CFType) -> Option<(f64, f64, f64, f64)> {
    let at: CGPoint = unpack(position, AXValueType::CGPoint)?;
    let extent: CGSize = unpack(size, AXValueType::CGSize)?;
    Some((at.x, at.y, extent.width, extent.height))
}

fn element_frame(element: &AXUIElement) -> Option<(f64, f64, f64, f64)> {
    let (position, size) = (attribute(element, "AXPosition")?, attribute(element, "AXSize")?);
    frame(&position, &size)
}

fn to_rect((x, y, width, height): (f64, f64, f64, f64)) -> Rect {
    Rect::from_edges(x.round() as i32, y.round() as i32, (x + width).round() as i32, (y + height).round() as i32)
}

fn windows_of(pid: i32) -> Vec<CFRetained<AXUIElement>> {
    attribute(&app(pid), "AXWindows").map(|list| elements(&list)).unwrap_or_default()
}

/// Accessibility does not name window numbers, so the window is found by its frame.
pub fn window(target: &WindowInfo) -> Option<CFRetained<AXUIElement>> {
    windows_of(target.pid).into_iter().find(|w| element_frame(w).is_some_and(|f| rules::same_frame(f, target.bounds)))
}

pub fn raise(window: &AXUIElement) {
    unsafe { window.perform_action(&CFString::from_static_str("AXRaise")) };
}

/// Raises the windows of a program that has none on screen, and returns whether there is nothing
/// left to raise. From macOS 26 on, unhiding alone can leave a program that was started hidden
/// off screen.
pub fn surface(pid: i32) -> bool {
    let windows = windows_of(pid);
    if windows.is_empty() || windows::visible().iter().any(|w| w.pid == pid) {
        return true;
    }
    for window in windows.iter().rev() {
        raise(window);
    }
    false
}

/// Presses the control of this window under the point, which works while other apps cover it.
pub fn press(target: &WindowInfo, at: (i32, i32)) -> Answer {
    control_at(target, at).map_or(Answer::Untouched, |control| perform_press(&control))
}

/// Chooses the item of an open menu under the point. A menu in the background closes over a click
/// without choosing anything.
pub fn choose(target: &WindowInfo, at: (i32, i32)) -> Answer {
    let Some(item) = element_at(&app(target.pid), at).filter(|item| string(item, "AXRole").as_deref() == Some("AXMenuItem") && takes_a_press(item)) else { return Answer::Untouched };
    perform_press(&item)
}

fn perform_press(control: &AXUIElement) -> Answer {
    unsafe { control.set_messaging_timeout(press::PATIENCE.as_secs_f32()) };
    let asked = Instant::now();
    let error = unsafe { control.perform_action(&CFString::from_static_str("AXPress")) };
    press::answer(error.0, asked.elapsed())
}

fn control_at(target: &WindowInfo, at: (i32, i32)) -> Option<CFRetained<AXUIElement>> {
    let app = app(target.pid);
    let window = window(target)?;
    let is_window = |value: CFRetained<CFType>| value.downcast_ref::<AXUIElement>() == Some(&*window);
    // A press gets past an open sheet or dialog that would stop a click, and what is typed next
    // goes to the focused window, so only a real click will do while that is another one.
    if !attribute(&app, "AXFocusedWindow").is_some_and(is_window) {
        return None;
    }
    let hit = element_at(&app, at)?;
    if !attribute(&hit, "AXWindow").is_some_and(is_window) {
        return None;
    }
    let names = names();
    let upward = iter::successors(Some(hit), |element| attribute(element, "AXParent")?.downcast().ok()).map_while(|element| {
        let shape = shape(&element, &names)?;
        let node = Node { role: shape.role, frame: shape.frame.unwrap_or_default(), enabled: shape.enabled, ..Node::default() };
        Some((element, node))
    });
    press::control(upward, at).filter(|control| takes_a_press(control))
}

/// What the app shows at the point, whatever other apps have on top of it.
fn element_at(app: &AXUIElement, (x, y): (i32, i32)) -> Option<CFRetained<AXUIElement>> {
    let mut hit: *const AXUIElement = ptr::null();
    let error = unsafe { app.copy_element_at_position(x as f32, y as f32, NonNull::from(&mut hit)) };
    let hit = NonNull::new(hit.cast_mut()).filter(|_| error == AXError::Success)?;
    Some(unsafe { CFRetained::from_raw(hit) })
}

fn takes_a_press(element: &AXUIElement) -> bool {
    let mut names: *const CFArray = ptr::null();
    let error = unsafe { element.copy_action_names(NonNull::from(&mut names)) };
    let Some(names) = NonNull::new(names.cast_mut()).filter(|_| error == AXError::Success) else { return false };
    let names = unsafe { CFRetained::from_raw(names) };
    objects(&names).iter().any(|name| text(&name).as_deref() == Some("AXPress"))
}

/// Puts the app's windows onto the area. Returns whether the app has one yet.
pub fn place(pid: i32, area: Rect) -> bool {
    windows_of(pid).iter().filter(|window| settle(window, area)).count() > 0
}

/// A window that can grow fills the area, any other sits in the middle. Returns whether this is
/// a window of the program's work at all.
fn settle(window: &AXUIElement, area: Rect) -> bool {
    let standard = match string(window, "AXSubrole").as_deref() {
        Some("AXStandardWindow") => true,
        Some("AXDialog" | "AXFloatingWindow" | "AXSystemDialog") => false,
        _ => return false,
    };
    if standard && fill(window, area) {
        return true;
    }
    if let Some(now) = element_frame(window).map(to_rect)
        && (standard || !rules::covers(area, now))
    {
        move_to(window, area.x + (area.width - now.width) / 2, area.y + (area.height - now.height) / 2);
    }
    true
}

/// Returns whether the window took the size. Whether it can is not asked, as macOS 27 says no
/// while a program is hidden.
fn fill(window: &AXUIElement, area: Rect) -> bool {
    let frame = || element_frame(window).map(to_rect);
    let fills = |now: Rect| now.x == area.x && now.width == area.width && now.bottom() == area.bottom();
    if frame().is_some_and(fills) {
        return true;
    }
    move_to(window, area.x, area.y);
    resize(window, area.width, area.height);
    // The menu bar keeps the window below it, which leaves less room than the screen has.
    if let Some(now) = frame().filter(|now| now.y > area.y) {
        resize(window, area.width, area.bottom() - now.y);
    }
    frame().is_some_and(fills)
}

fn move_to(window: &AXUIElement, x: i32, y: i32) {
    let mut at = CGPoint::new(x.into(), y.into());
    let value = unsafe { AXValue::new(AXValueType::CGPoint, NonNull::from(&mut at).cast()) };
    put(window, "AXPosition", value);
}

fn resize(window: &AXUIElement, width: i32, height: i32) {
    let mut size = CGSize::new(width.into(), height.into());
    let value = unsafe { AXValue::new(AXValueType::CGSize, NonNull::from(&mut size).cast()) };
    put(window, "AXSize", value);
}

fn put(element: &AXUIElement, name: &str, value: Option<CFRetained<AXValue>>) {
    if let Some(value) = value {
        unsafe { element.set_attribute_value(&CFString::from_str(name), &value) };
    }
}

/// Keeps placing an app's windows on a screen as they open, for as long as this lives. The main
/// run loop hears of them.
pub struct Placing {
    source: CFRetained<CFRunLoopSource>,
    _observer: CFRetained<AXObserver>,
}

// The observer and its source are only held here. The main run loop uses them.
unsafe impl Send for Placing {}

impl Placing {
    pub fn watch(pid: i32, display: u32) -> Option<Placing> {
        let mut observer: *mut AXObserver = ptr::null_mut();
        let made = unsafe { AXObserver::create(pid, Some(opened), NonNull::from(&mut observer)) };
        let observer = NonNull::new(observer).filter(|_| made == AXError::Success)?;
        let observer = unsafe { CFRetained::from_raw(observer) };
        unsafe { observer.add_notification(&app(pid), &CFString::from_static_str("AXWindowCreated"), ptr::without_provenance_mut(display as usize)) };
        let source = unsafe { observer.run_loop_source() };
        CFRunLoop::main()?.add_source(Some(&source), unsafe { kCFRunLoopDefaultMode });
        Some(Placing { source, _observer: observer })
    }
}

impl Drop for Placing {
    fn drop(&mut self) {
        self.source.invalidate();
    }
}

unsafe extern "C-unwind" fn opened(_: NonNull<AXObserver>, element: NonNull<AXUIElement>, _: NonNull<CFString>, display: *mut c_void) {
    settle(unsafe { element.as_ref() }, windows::display_bounds(display.addr() as u32));
}

/// The app in front, which accessibility answers at once and from any thread.
pub fn front_pid() -> i32 {
    let system = unsafe { AXUIElement::new_system_wide() };
    let Some(front) = attribute(&system, "AXFocusedApplication") else { return 0 };
    let Some(front) = front.downcast_ref::<AXUIElement>() else { return 0 };
    let mut pid = 0;
    unsafe { front.pid(NonNull::from(&mut pid)) };
    pid
}

/// Setting the app frontmost through accessibility works for a background app, where
/// activating it through NSRunningApplication alone may be turned down.
pub fn activate(pid: i32) {
    if pid <= 0 {
        return;
    }
    set(&app(pid), "AXFrontmost", true);
    if let Some(running) = NSRunningApplication::runningApplicationWithProcessIdentifier(pid) {
        running.activateWithOptions(NSApplicationActivationOptions::empty());
    }
}

/// A minimized window keeps its frame in accessibility, but when that does not match, the app's
/// only minimized window is the one.
pub fn minimized(target: &WindowInfo) -> Option<CFRetained<AXUIElement>> {
    let mut minimized: Vec<_> = windows_of(target.pid).into_iter().filter(|w| attribute(w, "AXMinimized").as_deref().and_then(flag) == Some(true)).collect();
    match minimized.iter().position(|w| element_frame(w).is_some_and(|f| rules::same_frame(f, target.bounds))) {
        Some(i) => Some(minimized.swap_remove(i)),
        None if minimized.len() == 1 => minimized.pop(),
        None => None,
    }
}

pub fn unminimize(window: &AXUIElement) {
    set(window, "AXMinimized", false);
}

/// The attributes a walk reads of every element at once, in this order.
const SHAPE: [&str; 6] = ["AXRole", "AXSubrole", "AXPosition", "AXSize", "AXEnabled", "AXChildren"];

/// One element as a walk meets it: its shape, read in a single call, and where it hangs.
struct Visit {
    element: CFRetained<AXUIElement>,
    parent_role: Option<String>,
    parent: Option<usize>,
    clip: Rect,
    depth: usize,
}

struct Shape {
    role: String,
    subrole: Option<String>,
    frame: Option<Rect>,
    enabled: bool,
    children: Vec<CFRetained<AXUIElement>>,
}

fn shape(element: &AXUIElement, names: &CFArray) -> Option<Shape> {
    let mut values: *const CFArray = ptr::null();
    let error = unsafe { element.copy_multiple_attribute_values(names, AXCopyMultipleAttributeOptions::empty(), NonNull::from(&mut values)) };
    let values = NonNull::new(values.cast_mut()).filter(|_| error == AXError::Success)?;
    let values = unsafe { CFRetained::from_raw(values) };
    let value = |i: usize| objects(&values).get(i);
    let (role, position, size) = (value(0)?, value(2), value(3));
    Some(Shape {
        role: text(&role)?,
        subrole: value(1).as_deref().and_then(text),
        frame: position.zip(size).and_then(|(position, size)| frame(&position, &size)).map(to_rect),
        enabled: value(4).as_deref().and_then(flag).unwrap_or(true),
        children: value(5).as_deref().map(elements).unwrap_or_default(),
    })
}

fn names() -> CFRetained<CFArray> {
    let names: Vec<CFRetained<CFString>> = SHAPE.iter().map(|name| CFString::from_static_str(name)).collect();
    let names: Vec<&CFString> = names.iter().map(|name| &**name).collect();
    // An array of strings is an array of objects.
    unsafe { CFRetained::cast_unchecked(CFArray::from_objects(&names)) }
}

fn string(element: &AXUIElement, name: &str) -> Option<String> {
    attribute(element, name).as_deref().and_then(text)
}

/// Walks the window's tree depth first, each element cut to what its scroll areas show, until
/// `budget` runs out. `visit` gets the element, its shape and the part of it in sight, and says
/// where the element lands among the ones kept, which its children then hang from.
fn walk(root: &AXUIElement, area: Rect, budget: Duration, mut visit: impl FnMut(&AXUIElement, &Shape, Rect, Option<usize>, Option<&str>) -> Option<usize>) {
    let deadline = Instant::now() + budget;
    let names = names();
    let mut pending = vec![Visit { element: root.retain(), parent_role: None, parent: None, clip: area, depth: 0 }];
    while let Some(next) = pending.pop() {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            break;
        }
        unsafe { next.element.set_messaging_timeout(left.as_secs_f32().min(0.5)) };
        let Some(shape) = shape(&next.element, &names) else { continue };
        let seen = shape.frame.map(|f| f.intersect(next.clip)).unwrap_or_default();
        let kept = visit(&next.element, &shape, seen, next.parent, next.parent_role.as_deref());
        // What a scroll area holds reaches past its edges, out of sight.
        let inner = match (shape.role.as_str(), shape.frame) {
            ("AXScrollArea", Some(f)) => next.clip.intersect(f),
            _ => next.clip,
        };
        if next.depth >= DEEPEST {
            continue;
        }
        for child in shape.children.into_iter().rev() {
            pending.push(Visit { element: child, parent_role: Some(shape.role.clone()), parent: kept.or(next.parent), clip: inner, depth: next.depth + 1 });
        }
    }
}

/// The window's controls cut to the area, or `None` when its tree cannot be read. The walk ends
/// after a moment and a half with what it found by then, so a slow app holds up a look only
/// that long.
pub fn controls(target: &WindowInfo, area: Rect) -> Option<Vec<Node>> {
    let root = window(target)?;
    let mut nodes = Vec::new();
    walk(&root, area, Duration::from_millis(1500), |element, shape, seen, _, parent| {
        let mut node = Node { role: shape.role.clone(), subrole: shape.subrole.clone(), parent: parent.map(str::to_owned), frame: seen, enabled: shape.enabled, ..Node::default() };
        let role = roles::role(&node).filter(|_| !seen.is_empty())?;
        if !roles::is_password(node.subrole.as_deref()) {
            node.title = string(element, "AXTitle");
            node.label = string(element, "AXDescription");
            if role == "text" {
                node.text = string(element, "AXValue");
            }
        }
        nodes.push(node);
        None
    });
    Some(nodes)
}

/// Every element of the window in sight, containers included, for the pinboard to mark.
pub fn parts(target: &WindowInfo) -> Option<Vec<Part>> {
    let root = window(target)?;
    let mut parts: Vec<Part> = Vec::new();
    walk(&root, target.bounds, Duration::from_millis(1500), |element, shape, seen, parent, _| {
        if seen.is_empty() {
            return None;
        }
        let secret = roles::is_password(shape.subrole.as_deref());
        let name = if secret {
            String::new()
        } else {
            let value = (shape.role == "AXStaticText").then(|| string(element, "AXValue")).flatten();
            [value, string(element, "AXTitle"), string(element, "AXDescription")].into_iter().flatten().map(|raw| roles::one_line(&raw)).find(|n| !n.is_empty()).unwrap_or_default()
        };
        let local = string(element, "AXRoleDescription").unwrap_or_default();
        parts.push(Part { kind: roles::kind(&shape.role), local, name, bounds: seen, parent, layer: 0 });
        Some(parts.len() - 1)
    });
    Some(parts)
}
