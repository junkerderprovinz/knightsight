//! Pictures of the share. PrintWindow lets the window draw itself, so whatever lies on top of
//! it stays private, and it keeps working while the window is covered, minimized or in a
//! disconnected session, where a copy off the screen sees nothing.

use std::ffi::c_void;

use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, GdiFlush, GetDC, HDC, ReleaseDC, SRCCOPY,
    SelectObject,
};
use windows::Win32::Storage::Xps::{PRINT_WINDOW_FLAGS, PrintWindow};
use windows::Win32::UI::WindowsAndMessaging::GetWindowRect;

use super::window;
use crate::{Refusal, Shot};
use crate::geometry::Rect;

const RENDER_FULL_CONTENT: PRINT_WINDOW_FLAGS = PRINT_WINDOW_FLAGS(2);

/// The window with the menus and dialogs it owns on top, cut to its visible bounds.
pub(crate) fn window_with_popups(h: HWND) -> Result<Shot, Refusal> {
    let no_size = || Refusal::new("The shared window has no size right now.");
    let visible = window::bounds(h);
    let (whole, full) = print(h).ok_or_else(no_size)?;
    let crop = Rect::new(visible.x - full.x, visible.y - full.y, visible.width, visible.height).intersect(Rect::new(0, 0, full.width, full.height));
    if crop.is_empty() {
        return Err(no_size());
    }
    let mut shot = whole.crop(crop);
    for popup in window::popups(h).into_iter().rev() {
        if let Some((picture, at)) = print(popup) {
            shot.paint(&picture, at.x - visible.x, at.y - visible.y);
        }
    }
    Ok(shot)
}

fn print(h: HWND) -> Option<(Shot, Rect)> {
    let mut r = RECT::default();
    unsafe { GetWindowRect(h, &mut r).ok()? };
    let bounds = Rect::from_edges(r.left, r.top, r.right, r.bottom);
    let shot = draw(bounds, |dc, _| {
        let _ = unsafe { PrintWindow(h, dc, RENDER_FULL_CONTENT) };
    })?;
    Some((shot, bounds))
}

/// An area copied off the screen, with whatever shows there.
pub(crate) fn screen(area: Rect) -> Result<Shot, Refusal> {
    draw(area, |dc, screen| {
        let _ = unsafe { BitBlt(dc, 0, 0, area.width, area.height, Some(screen), area.x, area.y, SRCCOPY) };
    })
    .ok_or_else(|| Refusal::new("The shared area has no size right now."))
}

// Lets `paint` draw into a bitmap of the area's size and reads it back. It gets the memory DC to
// draw into and the screen's.
fn draw(area: Rect, paint: impl FnOnce(HDC, HDC)) -> Option<Shot> {
    if area.is_empty() {
        return None;
    }
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: area.width,
            // Negative for rows from the top.
            biHeight: -area.height,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    unsafe {
        let screen = GetDC(None);
        let dc = CreateCompatibleDC(Some(screen));
        let mut bits: *mut c_void = std::ptr::null_mut();
        let shot = match CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0) {
            Ok(bitmap) => {
                let before = SelectObject(dc, bitmap.into());
                paint(dc, screen);
                let _ = GdiFlush();
                let count = area.width as usize * area.height as usize;
                let bgra = std::slice::from_raw_parts(bits as *const u8, count * 4);
                let pixels = bgra.as_chunks::<4>().0.iter().flat_map(|p| [p[2], p[1], p[0]]).collect();
                SelectObject(dc, before);
                let _ = DeleteObject(bitmap.into());
                Some(Shot { width: area.width as u32, height: area.height as u32, pixels })
            }
            Err(_) => None,
        };
        let _ = DeleteDC(dc);
        ReleaseDC(None, screen);
        shot
    }
}
