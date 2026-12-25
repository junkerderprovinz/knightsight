//! Pictures of the share. PrintWindow lets the window draw itself, so whatever lies on top of
//! it stays private, and it keeps working while the window is covered, minimized or in a
//! disconnected session, where a copy off the screen sees nothing.

use std::ffi::c_void;

use image::codecs::png::PngEncoder;
use image::imageops::{self, FilterType};
use image::{ExtendedColorType, ImageEncoder, RgbImage};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, GdiFlush, GetDC, HDC, ReleaseDC, SRCCOPY,
    SelectObject,
};
use windows::Win32::Storage::Xps::{PRINT_WINDOW_FLAGS, PrintWindow};
use windows::Win32::UI::WindowsAndMessaging::GetWindowRect;

use super::window;
use crate::Refusal;
use crate::geometry::Rect;

const RENDER_FULL_CONTENT: PRINT_WINDOW_FLAGS = PRINT_WINDOW_FLAGS(2);

/// A picture in rows of RGB pixels from the top.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Shot {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

impl Shot {
    /// The part of the picture inside `area`, which must lie within it.
    pub(crate) fn crop(&self, area: Rect) -> Shot {
        let row = self.width as usize * 3;
        let (left, width) = (area.x as usize * 3, area.width as usize * 3);
        let pixels = self.pixels.chunks_exact(row).skip(area.y as usize).take(area.height as usize).flat_map(|line| &line[left..left + width]).copied().collect();
        Shot { width: area.width as u32, height: area.height as u32, pixels }
    }

    /// Lays `other` over this picture with its top left corner at `x`, `y`, clipped to the edges.
    pub(crate) fn paint(&mut self, other: &Shot, x: i32, y: i32) {
        let overlap = Rect::new(x, y, other.width as i32, other.height as i32).intersect(Rect::new(0, 0, self.width as i32, self.height as i32));
        if overlap.is_empty() {
            return;
        }
        let width = overlap.width as usize * 3;
        for row in overlap.y..overlap.bottom() {
            let to = (row as usize * self.width as usize + overlap.x as usize) * 3;
            let from = ((row - y) as usize * other.width as usize + (overlap.x - x) as usize) * 3;
            self.pixels[to..to + width].copy_from_slice(&other.pixels[from..from + width]);
        }
    }

    pub(crate) fn png(&self, width: u32, height: u32) -> Vec<u8> {
        let mut image = RgbImage::from_raw(self.width, self.height, self.pixels.clone()).expect("a shot holds three bytes for every pixel");
        if (width, height) != (self.width, self.height) {
            image = imageops::resize(&image, width, height, FilterType::CatmullRom);
        }
        let mut png = Vec::new();
        PngEncoder::new(&mut png)
            .write_image(image.as_raw(), width, height, ExtendedColorType::Rgb8)
            .expect("encoding into memory does not fail");
        png
    }
}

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

#[cfg(test)]
mod tests {
    use super::*;

    // Each pixel carries its own coordinates, so a test can tell where it came from.
    fn numbered(width: u32, height: u32) -> Shot {
        let pixels = (0..height).flat_map(|y| (0..width).flat_map(move |x| [x as u8, y as u8, 0])).collect();
        Shot { width, height, pixels }
    }

    fn plain(width: u32, height: u32, value: u8) -> Shot {
        Shot { width, height, pixels: vec![value; (width * height * 3) as usize] }
    }

    fn at(shot: &Shot, x: u32, y: u32) -> [u8; 3] {
        let i = ((y * shot.width + x) * 3) as usize;
        [shot.pixels[i], shot.pixels[i + 1], shot.pixels[i + 2]]
    }

    #[test]
    fn a_crop_keeps_the_pixels_inside_the_area() {
        let crop = numbered(10, 8).crop(Rect::new(2, 3, 4, 2));
        assert_eq!((crop.width, crop.height), (4, 2));
        assert_eq!(at(&crop, 0, 0), [2, 3, 0]);
        assert_eq!(at(&crop, 3, 1), [5, 4, 0]);
    }

    #[test]
    fn a_popup_is_painted_over_the_window_at_its_offset() {
        let mut shot = plain(10, 10, 0);
        shot.paint(&plain(3, 2, 9), 4, 5);
        assert_eq!(at(&shot, 4, 5), [9, 9, 9]);
        assert_eq!(at(&shot, 6, 6), [9, 9, 9]);
        assert_eq!(at(&shot, 7, 6), [0, 0, 0]);
        assert_eq!(at(&shot, 4, 7), [0, 0, 0]);
    }

    #[test]
    fn a_popup_reaching_past_the_window_is_clipped() {
        let mut shot = plain(4, 4, 0);
        shot.paint(&numbered(4, 4), -2, 2);
        assert_eq!(at(&shot, 0, 2), [2, 0, 0]);
        assert_eq!(at(&shot, 1, 3), [3, 1, 0]);
        assert_eq!(at(&shot, 2, 2), [0, 0, 0]);
        assert_eq!(shot.pixels.len(), 48);
    }

    #[test]
    fn a_popup_wholly_outside_leaves_the_picture_alone() {
        let mut shot = plain(4, 4, 1);
        shot.paint(&plain(2, 2, 9), 10, -10);
        assert_eq!(shot, plain(4, 4, 1));
    }

    #[test]
    fn the_picture_is_a_png_of_the_size_asked() {
        let png = numbered(20, 10).png(10, 5);
        assert_eq!(&png[1..4], b"PNG");
        let width = u32::from_be_bytes(png[16..20].try_into().unwrap());
        let height = u32::from_be_bytes(png[20..24].try_into().unwrap());
        assert_eq!((width, height), (10, 5));
    }
}
