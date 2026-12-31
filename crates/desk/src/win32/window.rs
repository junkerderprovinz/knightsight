//! What the desk asks of top-level windows: where they are, who owns them, which windows hang
//! off them and how to bring one to the front.

use std::ffi::c_void;
use std::thread;
use std::time::Duration;

use windows::Win32::Foundation::{CloseHandle, FILETIME, HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute};
use windows::Win32::Graphics::Gdi::{CombineRgn, CreateRectRgn, DeleteObject, NULLREGION, RGN_DIFF, ScreenToClient};
use windows::Win32::System::SystemInformation::GetTickCount;
use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentProcessId, GetCurrentThreadId, GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
use windows::Win32::UI::HiDpi::{GetWindowDpiAwarenessContext, PhysicalToLogicalPointForPerMonitorDPI, SetThreadDpiAwarenessContext};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, IsWindowEnabled, LASTINPUTINFO, SetActiveWindow};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::BOOL;

use crate::geometry::Rect;

pub(crate) const UNTITLED: &str = "Untitled window";

/// Moves a window in the stack without moving, sizing or activating it.
const KEEP_PLACE: SET_WINDOW_POS_FLAGS = SET_WINDOW_POS_FLAGS(SWP_NOSIZE.0 | SWP_NOMOVE.0 | SWP_NOACTIVATE.0);

/// Calls `visit` for every top-level window, topmost first, or for every child of `parent`,
/// until it answers false.
pub(crate) fn each(parent: Option<HWND>, mut visit: impl FnMut(HWND) -> bool) {
    unsafe extern "system" fn step(h: HWND, data: LPARAM) -> BOOL {
        let visit = unsafe { &mut *(data.0 as *mut &mut dyn FnMut(HWND) -> bool) };
        visit(h).into()
    }
    let mut visit: &mut dyn FnMut(HWND) -> bool = &mut visit;
    let data = LPARAM(&mut visit as *mut _ as isize);
    unsafe {
        match parent {
            None => {
                let _ = EnumWindows(Some(step), data);
            }
            Some(parent) => {
                let _ = EnumChildWindows(Some(parent), Some(step), data);
            }
        }
    }
}

pub(crate) fn root(h: HWND) -> HWND {
    if h.is_invalid() { h } else { unsafe { GetAncestor(h, GA_ROOT) } }
}

pub(crate) fn root_at(x: i32, y: i32) -> HWND {
    root(unsafe { WindowFromPoint(POINT { x, y }) })
}

/// The top window at the point other than the app's own, for when one of its windows lies over
/// a shared region. Click-through windows are passed over the way WindowFromPoint does.
pub(crate) fn other_at(x: i32, y: i32) -> Option<HWND> {
    let mut found = None;
    each(None, |h| {
        let passed = !is_visible(h) || is_cloaked(h) || is_own(h) || !takes_clicks(h) || !bounds(h).contains(x, y);
        if !passed {
            found = Some(h);
        }
        passed
    });
    found
}

/// The DWM bounds leave out the invisible resize border that GetWindowRect counts.
pub(crate) fn bounds(h: HWND) -> Rect {
    let mut r = RECT::default();
    let framed = unsafe { DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut RECT as *mut c_void, size_of::<RECT>() as u32) };
    if framed.is_err() {
        let _ = unsafe { GetWindowRect(h, &mut r) };
    }
    Rect::from_edges(r.left, r.top, r.right, r.bottom)
}

pub(crate) fn title(h: HWND) -> String {
    let mut text = [0u16; 256];
    let length = unsafe { GetWindowTextW(h, &mut text) };
    if length > 0 { String::from_utf16_lossy(&text[..length as usize]) } else { UNTITLED.to_owned() }
}

pub(crate) fn class(h: HWND) -> String {
    let mut text = [0u16; 256];
    let length = unsafe { GetClassNameW(h, &mut text) };
    String::from_utf16_lossy(&text[..length.max(0) as usize])
}

pub(crate) fn pid(h: HWND) -> u32 {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
    pid
}

fn thread_of(h: HWND) -> u32 {
    unsafe { GetWindowThreadProcessId(h, None) }
}

pub(crate) fn is_own(h: HWND) -> bool {
    pid(h) == unsafe { GetCurrentProcessId() }
}

/// The process behind a window and when it started. Windows hands the handle of a closed
/// window and the id of an ended process on to newcomers, so a window is known by both. Asks
/// for limited query rights, which a process running as administrator grants as well.
pub(crate) fn owner(h: HWND) -> (u32, u64) {
    let pid = pid(h);
    let Ok(process) = (unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }) else {
        return (pid, 0);
    };
    let (mut created, mut exited, mut kernel, mut user) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
    let started = match unsafe { GetProcessTimes(process, &mut created, &mut exited, &mut kernel, &mut user) } {
        Ok(()) => (u64::from(created.dwHighDateTime) << 32) | u64::from(created.dwLowDateTime),
        Err(_) => 0,
    };
    let _ = unsafe { CloseHandle(process) };
    (pid, started)
}

pub(crate) fn exists(h: HWND) -> bool {
    unsafe { IsWindow(Some(h)).as_bool() }
}

pub(crate) fn is_minimized(h: HWND) -> bool {
    unsafe { IsIconic(h).as_bool() }
}

pub(crate) fn is_visible(h: HWND) -> bool {
    unsafe { IsWindowVisible(h).as_bool() }
}

fn ex_style(h: HWND) -> u32 {
    unsafe { GetWindowLongW(h, GWL_EXSTYLE) as u32 }
}

pub(crate) fn is_topmost(h: HWND) -> bool {
    ex_style(h) & WS_EX_TOPMOST.0 != 0
}

pub(crate) fn is_tool_window(h: HWND) -> bool {
    ex_style(h) & WS_EX_TOOLWINDOW.0 != 0
}

/// Whether the window is one a person would pick: visible, titled and standing on its own.
pub(crate) fn offered(h: HWND) -> bool {
    let owned = unsafe { GetWindow(h, GW_OWNER) }.is_ok_and(|o| !o.is_invalid());
    is_visible(h) && !is_cloaked(h) && !is_tool_window(h) && takes_clicks(h) && !owned && title(h) != UNTITLED
}

/// Click-through windows let the press reach whatever lies under them.
pub(crate) fn takes_clicks(h: HWND) -> bool {
    ex_style(h) & WS_EX_TRANSPARENT.0 == 0
}

pub(crate) fn is_cloaked(h: HWND) -> bool {
    let mut cloaked = 0u32;
    let asked = unsafe { DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut cloaked as *mut u32 as *mut c_void, size_of::<u32>() as u32) };
    asked.is_ok() && cloaked != 0
}

fn next(h: HWND, step: GET_WINDOW_CMD) -> Option<HWND> {
    unsafe { GetWindow(h, step) }.ok().filter(|w| !w.is_invalid())
}

pub(crate) fn above(h: HWND) -> Option<HWND> {
    next(h, GW_HWNDPREV)
}

pub(crate) fn is_owned_by(h: HWND, owner: HWND) -> bool {
    let mut o = next(h, GW_OWNER);
    while let Some(w) = o {
        if w == owner {
            return true;
        }
        o = next(w, GW_OWNER);
    }
    false
}

/// The menus and dialogs a window owns, topmost first. They are windows of their own, so
/// neither a picture of the owner nor a click on it reaches them.
pub(crate) fn popups(root: HWND) -> Vec<HWND> {
    let mut found = Vec::new();
    each(None, |h| {
        if is_visible(h) && !is_cloaked(h) && is_owned_by(h, root) {
            found.push(h);
        }
        true
    });
    found
}

/// The windows Chromium draws a page into, WebView2 included. UI Automation reaches the page
/// from the window above it only while Chromium keeps its accessibility switched on, from this
/// one always.
pub(crate) fn pages(root: HWND) -> Vec<HWND> {
    let mut found = Vec::new();
    each(Some(root), |h| {
        if is_visible(h) && class(h) == "Chrome_RenderWidgetHostHWND" {
            found.push(h);
        }
        true
    });
    found
}

/// A minimized window draws nothing and takes no input. It comes back without focus at the
/// bottom of the stack, behind whatever the person is working in, and gets a moment to paint
/// before the first picture.
pub(crate) fn unminimise(h: HWND) -> bool {
    unsafe {
        let _ = SetWindowPos(h, Some(HWND_BOTTOM), 0, 0, 0, 0, KEEP_PLACE);
        let _ = ShowWindowAsync(h, SW_SHOWNOACTIVATE);
        for _ in 0..40 {
            if !is_minimized(h) {
                break;
            }
            thread::sleep(Duration::from_millis(25));
        }
        let _ = SetWindowPos(h, Some(HWND_BOTTOM), 0, 0, 0, 0, KEEP_PLACE);
    }
    if is_minimized(h) {
        return false;
    }
    thread::sleep(Duration::from_millis(300));
    true
}

/// A menu opens topmost, which would put it over whatever the person works in. Placed right
/// under the next window above the share it stays open and still takes clicks.
pub(crate) fn sink_popups(root: HWND) {
    let front = unsafe { GetForegroundWindow() };
    if front == root || is_owned_by(front, root) {
        return;
    }
    let mut over = above(root);
    while let Some(w) = over.filter(|&w| is_own(w) || is_owned_by(w, root)) {
        over = above(w);
    }
    let Some(over) = over.filter(|&w| !is_topmost(w)) else { return };
    for popup in popups(root) {
        if is_topmost(popup) {
            let _ = unsafe { SetWindowPos(popup, Some(over), 0, 0, 0, 0, KEEP_PLACE) };
        }
    }
}

pub(crate) fn is_fully_covered(root: HWND) -> bool {
    let b = bounds(root);
    unsafe {
        let open = CreateRectRgn(b.x, b.y, b.right(), b.bottom());
        let mut covered = false;
        let mut w = above(root);
        while let Some(h) = w {
            if is_visible(h) && !is_owned_by(h, root) && !is_cloaked(h) && !is_tool_window(h) {
                let r = bounds(h);
                let cover = CreateRectRgn(r.x, r.y, r.right(), r.bottom());
                covered = CombineRgn(Some(open), Some(open), Some(cover), RGN_DIFF) == NULLREGION;
                let _ = DeleteObject(cover.into());
            }
            w = above(h);
        }
        let _ = DeleteObject(open.into());
        covered
    }
}

pub(crate) fn is_chromium(h: HWND) -> bool {
    class(h).starts_with("Chrome_WidgetWin")
}

pub(crate) fn is_browser(h: HWND) -> bool {
    is_chromium(h) || class(h) == "MozillaWindowClass"
}

/// Store apps take input through a composition layer that ignores posted messages.
pub(crate) fn needs_foreground(h: HWND) -> bool {
    matches!(class(h).as_str(), "ApplicationFrameWindow" | "Windows.UI.Core.CoreWindow")
}

/// Whether the window is a button in a dialog. While the dialog is not active, a press on such a
/// button only activates the dialog and is lost.
pub(crate) fn is_dialog_button(h: HWND) -> bool {
    class(h) == "Button" && class(root(h)) == "#32770"
}

/// Whether the window is a Windows Forms button that another window lies over. Such a button
/// checks what shows under the pointer and takes no click there.
pub(crate) fn is_covered_forms_button(h: HWND, x: i32, y: i32) -> bool {
    class(h).starts_with("WindowsForms10.BUTTON") && unsafe { IsWindowEnabled(h).as_bool() } && root_at(x, y) != root(h)
}

/// A modal dialog, such as a page's file picker, disables its owner until it closes, so keys
/// meant for the owner have to go to the dialog.
pub(crate) fn modal_dialog(root: HWND) -> Option<HWND> {
    if unsafe { IsWindowEnabled(root).as_bool() } {
        return None;
    }
    next(root, GW_ENABLEDPOPUP).filter(|&dialog| dialog != root)
}

pub(crate) fn popup_at(root: HWND, x: i32, y: i32) -> HWND {
    popups(root).into_iter().find(|&popup| bounds(popup).contains(x, y)).unwrap_or(root)
}

pub(crate) fn deepest(root: HWND, x: i32, y: i32) -> HWND {
    let mut current = root;
    loop {
        let child = unsafe { ChildWindowFromPointEx(current, to_client(current, x, y), CWP_SKIPINVISIBLE | CWP_SKIPTRANSPARENT) };
        if child.is_invalid() || child == current {
            return current;
        }
        current = child;
    }
}

/// A screen point in the units the window itself counts in, which differ from the screen's
/// when it is not DPI aware.
pub(crate) fn to_client(h: HWND, x: i32, y: i32) -> POINT {
    let mut p = POINT { x, y };
    unsafe {
        let before = SetThreadDpiAwarenessContext(GetWindowDpiAwarenessContext(h));
        let _ = PhysicalToLogicalPointForPerMonitorDPI(Some(h), &mut p);
        let _ = ScreenToClient(h, &mut p);
        SetThreadDpiAwarenessContext(before);
    }
    p
}

/// Where posted keys for the window go: the focus of its thread, which each thread keeps
/// whether or not it is in front. `None` when that focus lies in another window.
pub(crate) fn key_target(root: HWND) -> Option<HWND> {
    let mut info = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
    let _ = unsafe { GetGUIThreadInfo(thread_of(root), &mut info) };
    focus_within(root, info.hwndFocus, self::root)
}

/// The thread's focus counts only inside the shared window. Programs such as Firefox run all
/// their windows on one thread, and its focus may sit in whichever of them the person uses.
pub(crate) fn focus_within(root: HWND, focus: HWND, root_of: impl Fn(HWND) -> HWND) -> Option<HWND> {
    if focus.is_invalid() {
        return Some(root);
    }
    (root_of(focus) == root).then_some(focus)
}

pub(crate) fn idle() -> Duration {
    let mut info = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    let _ = unsafe { GetLastInputInfo(&mut info) };
    Duration::from_millis(u64::from(unsafe { GetTickCount() }.wrapping_sub(info.dwTime)))
}

/// A background process may only move the foreground while attached to the input of the
/// thread that has it.
pub(crate) fn activate(h: HWND) -> bool {
    unsafe {
        let front = GetForegroundWindow();
        if front == h {
            return true;
        }
        let (me, them) = (GetCurrentThreadId(), thread_of(front));
        let _ = AttachThreadInput(me, them, true);
        let _ = SetForegroundWindow(h);
        let _ = BringWindowToTop(h);
        let _ = AttachThreadInput(me, them, false);
        thread::sleep(Duration::from_millis(150));
        GetForegroundWindow() == h
    }
}

/// Makes a window the active one of its own thread, which is as far as a program in the
/// background gets, so the front stays with whoever has it.
pub(crate) fn activate_within_thread(h: HWND) {
    let mut info = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
    let _ = unsafe { GetGUIThreadInfo(thread_of(h), &mut info) };
    if info.hwndActive == h {
        return;
    }
    // Activating waits for the window's answer, which one that hangs would never give.
    let answers = unsafe { SendMessageTimeoutW(h, WM_NULL, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, 500, None) };
    if answers.0 == 0 {
        return;
    }
    unsafe {
        let (me, them) = (GetCurrentThreadId(), thread_of(h));
        if AttachThreadInput(me, them, true).as_bool() {
            let _ = SetActiveWindow(h);
            let _ = AttachThreadInput(me, them, false);
        }
    }
}

pub(crate) fn cursor() -> POINT {
    let mut p = POINT::default();
    let _ = unsafe { GetCursorPos(&mut p) };
    p
}

pub(crate) fn put_cursor(p: POINT) {
    let _ = unsafe { SetCursorPos(p.x, p.y) };
}

#[cfg(test)]
mod tests {
    use super::*;

    fn h(n: isize) -> HWND {
        HWND(n as _)
    }

    // Two windows of one program on one thread: 10 is shared, 20 is where the person types.
    fn ancestry(control: HWND) -> HWND {
        match control.0 as isize {
            11 | 12 => h(10),
            21 => h(20),
            other => h(other),
        }
    }

    #[test]
    fn focus_inside_the_shared_window_takes_the_keys() {
        assert_eq!(focus_within(h(10), h(12), ancestry), Some(h(12)));
    }

    #[test]
    fn focus_in_another_window_of_the_same_thread_is_passed_over() {
        assert_eq!(focus_within(h(10), h(21), ancestry), None);
        assert_eq!(focus_within(h(10), h(20), ancestry), None);
    }

    #[test]
    fn a_thread_without_focus_leaves_the_keys_to_the_window_itself() {
        assert_eq!(focus_within(h(10), HWND::default(), ancestry), Some(h(10)));
    }
}
