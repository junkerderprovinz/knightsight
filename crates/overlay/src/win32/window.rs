//! The overlay's own windows and what it asks Windows about other programs' windows.

use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateSolidBrush, DeleteObject, EndPaint, FillRect, GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint, MonitorFromRect, PAINTSTRUCT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, GetDpiForWindow, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, w};

use crate::Rect;

pub const OVERLAY: PCWSTR = w!("KnightSightOverlay");
const EDGE: PCWSTR = w!("KnightSightEdge");

/// Moves and stacking that leave the person's focus where it is.
pub const KEEP_PLACE: SET_WINDOW_POS_FLAGS = SET_WINDOW_POS_FLAGS(SWP_NOMOVE.0 | SWP_NOSIZE.0 | SWP_NOACTIVATE.0);

pub fn register(procedure: WNDPROC) {
    let instance = unsafe { GetModuleHandleW(None) }.unwrap_or_default().into();
    for (name, procedure) in [(OVERLAY, procedure), (EDGE, Some(strip))] {
        let class = WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: procedure, hInstance: instance, lpszClassName: name, ..Default::default() };
        unsafe { RegisterClassExW(&class) };
    }
}

/// A borderless window of the overlay that never shows in the taskbar.
pub fn create(class: PCWSTR, extra: WINDOW_EX_STYLE) -> HWND {
    let instance = unsafe { GetModuleHandleW(None) }.unwrap_or_default();
    unsafe { CreateWindowExW(WS_EX_TOOLWINDOW | extra, class, w!("KnightSight"), WS_POPUP, 0, 0, 0, 0, None, None, Some(instance.into()), None) }.unwrap_or_default()
}

/// Layered, click-through and never activated, for what only shows.
pub fn passive(layered: bool) -> HWND {
    let layer = if layered { WS_EX_LAYERED } else { WINDOW_EX_STYLE(0) };
    create(OVERLAY, layer | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE)
}

/// One strip of the frame, which paints itself in the colour it was last given.
pub fn edge() -> HWND {
    let h = create(EDGE, WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE);
    let _ = unsafe { SetLayeredWindowAttributes(h, COLORREF(0), 230, LWA_ALPHA) };
    h
}

pub fn paint_edge(h: HWND, colour: u32) {
    if (unsafe { GetWindowLongPtrW(h, GWLP_USERDATA) }) as u32 != colour {
        unsafe { SetWindowLongPtrW(h, GWLP_USERDATA, colour as isize) };
        let _ = unsafe { windows::Win32::Graphics::Gdi::InvalidateRect(Some(h), None, false) };
    }
}

unsafe extern "system" fn strip(h: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match message {
        WM_PAINT => {
            let mut paint = PAINTSTRUCT::default();
            let dc = unsafe { BeginPaint(h, &mut paint) };
            let brush = unsafe { CreateSolidBrush(COLORREF(GetWindowLongPtrW(h, GWLP_USERDATA) as u32)) };
            unsafe {
                FillRect(dc, &paint.rcPaint, brush);
                let _ = DeleteObject(brush.into());
                let _ = EndPaint(h, &paint);
            }
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        _ => unsafe { DefWindowProcW(h, message, w, l) },
    }
}

pub fn place(h: HWND, r: Rect) {
    if bounds(h) != r {
        let _ = unsafe { SetWindowPos(h, None, r.x, r.y, r.width, r.height, SWP_NOACTIVATE | SWP_NOZORDER) };
    }
    show(h);
}

pub fn show(h: HWND) {
    if !is_visible(h) {
        let _ = unsafe { ShowWindow(h, SW_SHOWNOACTIVATE) };
    }
}

pub fn hide(h: HWND) {
    if is_visible(h) {
        let _ = unsafe { ShowWindow(h, SW_HIDE) };
    }
}

pub fn is_visible(h: HWND) -> bool {
    unsafe { IsWindowVisible(h) }.as_bool()
}

pub fn bounds(h: HWND) -> Rect {
    let mut r = RECT::default();
    let _ = unsafe { GetWindowRect(h, &mut r) };
    Rect::from_edges(r.left, r.top, r.right, r.bottom)
}

pub fn exists(h: HWND) -> bool {
    unsafe { IsWindow(Some(h)) }.as_bool()
}

pub fn is_own(h: HWND) -> bool {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
    pid == unsafe { GetCurrentProcessId() }
}

/// The next window up in the z-order.
pub fn above(h: HWND) -> Option<HWND> {
    unsafe { GetWindow(h, GW_HWNDPREV) }.ok().filter(|w| !w.is_invalid())
}

pub fn is_topmost(h: HWND) -> bool {
    (unsafe { GetWindowLongPtrW(h, GWL_EXSTYLE) }) as u32 & WS_EX_TOPMOST.0 != 0
}

pub fn is_owned_by(h: HWND, owner: HWND) -> bool {
    let mut at = unsafe { GetWindow(h, GW_OWNER) }.ok();
    while let Some(o) = at.filter(|o| !o.is_invalid()) {
        if o == owner {
            return true;
        }
        at = unsafe { GetWindow(o, GW_OWNER) }.ok();
    }
    false
}

pub fn set_topmost(h: HWND, topmost: bool) {
    if is_topmost(h) != topmost {
        let _ = unsafe { SetWindowPos(h, Some(if topmost { HWND_TOPMOST } else { HWND_NOTOPMOST }), 0, 0, 0, 0, KEEP_PLACE) };
    }
}

pub fn put_under(h: HWND, over: HWND) {
    let _ = unsafe { SetWindowPos(h, Some(over), 0, 0, 0, 0, KEEP_PLACE) };
}

/// Lifts a window to the top of the normal ones. Windows ignores HWND_TOP from a program in
/// the background, but dropping back from topmost lands on top of them too.
pub fn lift(h: HWND) {
    let _ = unsafe { SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, KEEP_PLACE) };
    let _ = unsafe { SetWindowPos(h, Some(HWND_NOTOPMOST), 0, 0, 0, 0, KEEP_PLACE) };
}

/// The top-level window showing at a screen point, passing over the overlay's own windows.
pub fn root_at(x: i32, y: i32) -> Option<HWND> {
    let mut found = None;
    let mut at = unsafe { GetTopWindow(None) }.ok();
    while let Some(h) = at.filter(|h| !h.is_invalid()) {
        let transparent = (unsafe { GetWindowLongPtrW(h, GWL_EXSTYLE) }) as u32 & WS_EX_TRANSPARENT.0 != 0;
        if is_visible(h) && !is_own(h) && !transparent && bounds(h).contains(x, y) {
            found = Some(h);
            break;
        }
        at = unsafe { GetWindow(h, GW_HWNDNEXT) }.ok();
    }
    found
}

fn monitor_info(r: Rect) -> MONITORINFO {
    let rect = RECT { left: r.x, top: r.y, right: r.right(), bottom: r.bottom() };
    let monitor = unsafe { MonitorFromRect(&rect, MONITOR_DEFAULTTONEAREST) };
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    let _ = unsafe { GetMonitorInfoW(monitor, &mut info) };
    info
}

/// The screen that holds most of the area.
pub fn screen_of(r: Rect) -> Rect {
    let m = monitor_info(r).rcMonitor;
    Rect::from_edges(m.left, m.top, m.right, m.bottom)
}

/// The scale against 96 DPI of the screen that holds most of the area.
pub fn scale_of(r: Rect) -> f32 {
    let rect = RECT { left: r.x, top: r.y, right: r.right(), bottom: r.bottom() };
    let monitor = unsafe { MonitorFromRect(&rect, MONITOR_DEFAULTTONEAREST) };
    dpi_scale(monitor)
}

pub fn scale_at(x: i32, y: i32) -> f32 {
    dpi_scale(unsafe { MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST) })
}

fn dpi_scale(monitor: windows::Win32::Graphics::Gdi::HMONITOR) -> f32 {
    let (mut x, mut y) = (96, 96);
    let _ = unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut x, &mut y) };
    x as f32 / 96.0
}

/// How many of the window's pixels make one at 96 DPI.
pub fn density(h: HWND) -> f32 {
    match unsafe { GetDpiForWindow(h) } {
        0 => 1.0,
        dpi => dpi as f32 / 96.0,
    }
}

pub fn virtual_screen() -> Rect {
    let metric = |index| unsafe { GetSystemMetrics(index) };
    Rect::new(metric(SM_XVIRTUALSCREEN), metric(SM_YVIRTUALSCREEN), metric(SM_CXVIRTUALSCREEN), metric(SM_CYVIRTUALSCREEN))
}

pub fn cursor() -> (i32, i32) {
    let mut p = POINT::default();
    let _ = unsafe { GetCursorPos(&mut p) };
    (p.x, p.y)
}

pub fn set_cursor(shape: PCWSTR) {
    if let Ok(cursor) = unsafe { LoadCursorW(None, shape) } {
        unsafe { SetCursor(Some(cursor)) };
    }
}

/// Whether the person has picked the dark theme for programs.
pub fn dark_theme() -> bool {
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
    let mut value = 1u32;
    let mut size = size_of::<u32>() as u32;
    let read = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
            w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut value as *mut u32 as *mut _),
            Some(&mut size),
        )
    };
    read.is_ok() && value == 0
}
