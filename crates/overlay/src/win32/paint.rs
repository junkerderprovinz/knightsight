//! Drawing for the layered windows: GDI+ paints anti-aliased shapes and text into a premultiplied
//! bitmap, which a layered window then takes whole, soft edges and shadow included.

use std::ffi::c_void;
use std::ptr::{null, null_mut};
use std::sync::OnceLock;

use windows::Win32::Foundation::{COLORREF, HWND, POINT, SIZE};
use windows::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, HBITMAP, HDC, HGDIOBJ,
    SelectObject,
};
use windows::Win32::Graphics::GdiPlus::*;
use windows::Win32::UI::WindowsAndMessaging::{ULW_ALPHA, UpdateLayeredWindow};
use windows::core::{PCWSTR, w};

use crate::canvas::{self, Align, Area, Weight, right_to_left};

const PREMULTIPLIED: i32 = 0xE200B;

/// GDI+ runs from the first canvas on, for as long as the process lives.
fn started() -> bool {
    static TOKEN: OnceLock<Option<usize>> = OnceLock::new();
    TOKEN
        .get_or_init(|| {
            let input = GdiplusStartupInput { GdiplusVersion: 1, ..Default::default() };
            let mut token = 0;
            let status = unsafe { GdiplusStartup(&mut token, &input, null_mut()) };
            (status == Ok).then_some(token)
        })
        .is_some()
}

/// Noto Sans, loaded from the app itself. GDI+ borrows the glyphs it lacks from the faces of
/// Windows.
fn faces() -> Option<*mut GpFontCollection> {
    static FACES: OnceLock<Option<usize>> = OnceLock::new();
    let faces = FACES.get_or_init(|| {
        if !started() {
            return None;
        }
        let mut faces = null_mut();
        if unsafe { GdipNewPrivateFontCollection(&mut faces) } != Ok {
            return None;
        }
        for weight in [Weight::Regular, Weight::SemiBold, Weight::Bold] {
            let bytes = weight.face();
            unsafe { GdipPrivateAddMemoryFont(faces, bytes.as_ptr().cast(), bytes.len() as i32) };
        }
        Some(faces as usize)
    });
    faces.map(|faces| faces as *mut GpFontCollection)
}

pub struct Font(*mut GpFont);

impl Font {
    pub fn new(size: f32, weight: Weight) -> Option<Font> {
        let (name, style) = match weight {
            Weight::Regular => (w!("Noto Sans"), FontStyleRegular),
            Weight::SemiBold => (w!("Noto Sans SemiBold"), FontStyleRegular),
            Weight::Bold => (w!("Noto Sans"), FontStyleBold),
        };
        let mut family = null_mut();
        if unsafe { GdipCreateFontFamilyFromName(name, faces()?, &mut family) } != Ok {
            return None;
        }
        let mut font = null_mut();
        let made = unsafe { GdipCreateFont(family, size, style.0, UnitPixel, &mut font) };
        unsafe { GdipDeleteFontFamily(family) };
        (made == Ok).then_some(Font(font))
    }
}

impl Drop for Font {
    fn drop(&mut self) {
        unsafe { GdipDeleteFont(self.0) };
    }
}

/// A premultiplied 32-bit bitmap with a GDI+ surface on it.
pub struct Canvas {
    dc: HDC,
    bitmap: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u8,
    image: *mut GpBitmap,
    graphics: *mut GpGraphics,
    origin: (f32, f32),
    pub width: i32,
    pub height: i32,
}

impl Canvas {
    pub fn new(width: i32, height: i32) -> Option<Canvas> {
        if width <= 0 || height <= 0 || !started() {
            return None;
        }
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        unsafe {
            let dc = CreateCompatibleDC(None);
            let mut bits: *mut c_void = null_mut();
            let bitmap = match CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0) {
                Result::Ok(bitmap) => bitmap,
                Err(_) => {
                    let _ = DeleteDC(dc);
                    return None;
                }
            };
            let old = SelectObject(dc, bitmap.into());
            let mut image = null_mut();
            GdipCreateBitmapFromScan0(width, height, 4 * width, PREMULTIPLIED, Some(bits as *const u8), &mut image);
            let mut graphics = null_mut();
            GdipGetImageGraphicsContext(image as *mut GpImage, &mut graphics);
            GdipSetSmoothingMode(graphics, SmoothingModeAntiAlias);
            GdipSetPixelOffsetMode(graphics, PixelOffsetModeHighQuality);
            GdipSetTextRenderingHint(graphics, TextRenderingHintAntiAliasGridFit);
            Some(Canvas {
                dc,
                bitmap,
                old,
                bits: bits as *mut u8,
                image,
                graphics,
                origin: (0.0, 0.0),
                width,
                height,
            })
        }
    }

    pub fn clear(&mut self, argb: u32) {
        unsafe { GdipGraphicsClear(self.graphics, argb) };
    }

    /// Moves everything drawn after by this much, so callers can draw in screen pixels.
    pub fn shift(&mut self, dx: f32, dy: f32) {
        self.origin = (self.origin.0 + dx, self.origin.1 + dy);
        unsafe { GdipTranslateWorldTransform(self.graphics, dx, dy, MatrixOrderPrepend) };
    }

    /// Lays the blurred shadow of this box over what is drawn so far.
    pub fn shade(&mut self, r: Area, deviation: f32, opacity: f32) {
        let pixels = unsafe {
            GdipFlush(self.graphics, FlushIntentionSync);
            std::slice::from_raw_parts_mut(self.bits, 4 * (self.width * self.height) as usize)
        };
        canvas::shade(pixels, self.width as usize, r.moved(self.origin.0, self.origin.1), deviation, opacity);
    }

    pub fn fill_rect(&mut self, r: Area, argb: u32) {
        with_brush(argb, |brush| unsafe { GdipFillRectangle(self.graphics, brush, r.x, r.y, r.width, r.height) });
    }

    pub fn stroke_rect(&mut self, r: Area, argb: u32, width: f32) {
        with_pen(argb, width, false, |pen| unsafe { GdipDrawRectangle(self.graphics, pen, r.x, r.y, r.width, r.height) });
    }

    pub fn fill_round(&mut self, r: Area, radius: f32, argb: u32) {
        with_rounded(r, radius, |path| with_brush(argb, |brush| unsafe { GdipFillPath(self.graphics, brush, path) }));
    }

    pub fn stroke_round(&mut self, r: Area, radius: f32, argb: u32, width: f32, dashed: bool) {
        with_rounded(r, radius, |path| {
            with_pen(argb, width, false, |pen| unsafe {
                if dashed {
                    // Counted in pen widths.
                    GdipSetPenDashArray(pen, [3.0, 3.0].as_ptr(), 2);
                }
                GdipDrawPath(self.graphics, pen, path)
            })
        });
    }

    pub fn fill_circle(&mut self, (cx, cy): (f32, f32), radius: f32, argb: u32) {
        with_brush(argb, |brush| unsafe { GdipFillEllipse(self.graphics, brush, cx - radius, cy - radius, 2.0 * radius, 2.0 * radius) });
    }

    pub fn stroke_circle(&mut self, (cx, cy): (f32, f32), radius: f32, argb: u32, width: f32) {
        with_pen(argb, width, false, |pen| unsafe { GdipDrawEllipse(self.graphics, pen, cx - radius, cy - radius, 2.0 * radius, 2.0 * radius) });
    }

    pub fn fill_polygon(&mut self, points: &[(f32, f32)], argb: u32) {
        let points = gdi_points(points);
        with_brush(argb, |brush| unsafe { GdipFillPolygon(self.graphics, brush, points.as_ptr(), points.len() as i32, FillModeAlternate) });
    }

    pub fn stroke_polygon(&mut self, points: &[(f32, f32)], argb: u32, width: f32) {
        let points = gdi_points(points);
        with_pen(argb, width, true, |pen| unsafe { GdipDrawPolygon(self.graphics, pen, points.as_ptr(), points.len() as i32) });
    }

    /// An open line with round ends and joins, or a dot for a single point.
    pub fn line(&mut self, points: &[(f32, f32)], argb: u32, width: f32) {
        match points {
            [] => {}
            [only] => self.fill_circle(*only, width / 2.0, argb),
            _ => {
                let points = gdi_points(points);
                with_pen(argb, width, true, |pen| unsafe { GdipDrawLines(self.graphics, pen, points.as_ptr(), points.len() as i32) });
            }
        }
    }

    pub fn text(&mut self, text: &str, font: &Font, argb: u32, r: Area, align: Align) {
        let wide: Vec<u16> = text.encode_utf16().collect();
        with_format(align, right_to_left(text), |format| {
            with_brush(argb, |brush| unsafe { GdipDrawString(self.graphics, PCWSTR(wide.as_ptr()), wide.len() as i32, font.0, &gdi(r), format, brush) })
        });
    }

    /// The width and height the text takes on one line.
    pub fn measure(&self, text: &str, font: &Font) -> (f32, f32) {
        let wide: Vec<u16> = text.encode_utf16().collect();
        let layout = RectF { X: 0.0, Y: 0.0, Width: 1e6, Height: 1e6 };
        let mut bounds = RectF::default();
        with_format(Align::Start, right_to_left(text), |format| unsafe {
            GdipMeasureString(self.graphics, PCWSTR(wide.as_ptr()), wide.len() as i32, font.0, &layout, format, &mut bounds, null_mut(), null_mut())
        });
        (bounds.Width, bounds.Height)
    }

    /// Hands the picture to a layered window at this spot on the screen.
    pub fn push(&mut self, window: HWND, (x, y): (i32, i32), alpha: u8) -> bool {
        unsafe { GdipFlush(self.graphics, FlushIntentionSync) };
        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: alpha, AlphaFormat: AC_SRC_ALPHA as u8 };
        let size = SIZE { cx: self.width, cy: self.height };
        let source = POINT::default();
        let at = POINT { x, y };
        unsafe { UpdateLayeredWindow(window, None, Some(&at), Some(&size), Some(self.dc), Some(&source), COLORREF(0), Some(&blend), ULW_ALPHA) }.is_ok()
    }

    /// The premultiplied pixel at this spot as ARGB.
    #[cfg(test)]
    pub fn pixel(&mut self, x: i32, y: i32) -> u32 {
        unsafe {
            GdipFlush(self.graphics, FlushIntentionSync);
            let at = self.bits.add(4 * (y * self.width + x) as usize) as *const u32;
            at.read()
        }
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            GdipDeleteGraphics(self.graphics);
            GdipDisposeImage(self.image as *mut GpImage);
            SelectObject(self.dc, self.old);
            let _ = DeleteObject(self.bitmap.into());
            let _ = DeleteDC(self.dc);
        }
    }
}

fn gdi(r: Area) -> RectF {
    RectF { X: r.x, Y: r.y, Width: r.width, Height: r.height }
}

fn gdi_points(points: &[(f32, f32)]) -> Vec<PointF> {
    points.iter().map(|&(x, y)| PointF { X: x, Y: y }).collect()
}

fn with_brush<T>(argb: u32, draw: impl FnOnce(*mut GpBrush) -> T) {
    let mut brush = null_mut();
    if unsafe { GdipCreateSolidFill(argb, &mut brush) } == Ok {
        draw(brush as *mut GpBrush);
        unsafe { GdipDeleteBrush(brush as *mut GpBrush) };
    }
}

fn with_pen<T>(argb: u32, width: f32, round: bool, draw: impl FnOnce(*mut GpPen) -> T) {
    let mut pen = null_mut();
    if unsafe { GdipCreatePen1(argb, width, UnitPixel, &mut pen) } != Ok {
        return;
    }
    if round {
        unsafe {
            GdipSetPenStartCap(pen, LineCapRound);
            GdipSetPenEndCap(pen, LineCapRound);
            GdipSetPenLineJoin(pen, LineJoinRound);
        }
    }
    draw(pen);
    unsafe { GdipDeletePen(pen) };
}

fn with_rounded(r: Area, radius: f32, draw: impl FnOnce(*mut GpPath)) {
    let mut path = null_mut();
    if unsafe { GdipCreatePath(FillModeAlternate, &mut path) } != Ok {
        return;
    }
    let d = (2.0 * radius).min(r.width).min(r.height);
    unsafe {
        GdipAddPathArc(path, r.x, r.y, d, d, 180.0, 90.0);
        GdipAddPathArc(path, r.x + r.width - d, r.y, d, d, 270.0, 90.0);
        GdipAddPathArc(path, r.x + r.width - d, r.y + r.height - d, d, d, 0.0, 90.0);
        GdipAddPathArc(path, r.x, r.y + r.height - d, d, d, 90.0, 90.0);
        GdipClosePathFigure(path);
    }
    draw(path);
    unsafe { GdipDeletePath(path) };
}

// Typographic, so text starts where its area does instead of a few pixels in.
fn with_format<T>(align: Align, from_right: bool, draw: impl FnOnce(*const GpStringFormat) -> T) {
    let mut generic = null_mut();
    let mut format = null_mut();
    unsafe {
        if GdipStringFormatGetGenericTypographic(&mut generic) != Ok || GdipCloneStringFormat(generic, &mut format) != Ok {
            draw(null());
            return;
        }
        let direction = if from_right { StringFormatFlagsDirectionRightToLeft.0 } else { 0 };
        GdipSetStringFormatFlags(format, StringFormatFlagsNoWrap.0 | direction);
        GdipSetStringFormatLineAlign(format, StringAlignmentCenter);
        match align {
            Align::Start => GdipSetStringFormatTrimming(format, StringTrimmingEllipsisCharacter),
            Align::Centre => GdipSetStringFormatAlign(format, StringAlignmentCenter),
        };
    }
    draw(format);
    unsafe { GdipDeleteStringFormat(format) };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fill_lands_in_the_bitmap_premultiplied() {
        let mut canvas = Canvas::new(20, 20).unwrap();
        canvas.fill_rect(Area::new(0.0, 0.0, 10.0, 20.0), 0x80ff_0000);
        assert_eq!(canvas.pixel(5, 5), 0x8080_0000);
        assert_eq!(canvas.pixel(15, 5), 0);
    }

    #[test]
    fn a_shift_moves_what_is_drawn_after_it() {
        let mut canvas = Canvas::new(20, 20).unwrap();
        canvas.shift(-100.0, -100.0);
        canvas.fill_rect(Area::new(110.0, 110.0, 5.0, 5.0), 0xff00_ff00);
        assert_eq!(canvas.pixel(12, 12), 0xff00_ff00);
        assert_eq!(canvas.pixel(2, 2), 0);
    }

    #[test]
    fn text_takes_room_and_ink() {
        let mut canvas = Canvas::new(200, 40).unwrap();
        let font = Font::new(13.0, Weight::SemiBold).unwrap();
        let (narrow, _) = canvas.measure("Clicking", &font);
        let (wide, high) = canvas.measure("Clicking and typing", &font);
        assert!(narrow > 20.0 && wide > narrow && high > 10.0);
        canvas.text("Clicking", &font, 0xff00_0000, Area::new(0.0, 0.0, 200.0, 40.0), Align::Start);
        assert!((0..200).any(|x| canvas.pixel(x, 20) >> 24 > 0));
    }

    fn ink(canvas: &mut Canvas) -> (i32, i32) {
        let columns: Vec<i32> =
            (0..canvas.width).filter(|&x| (0..canvas.height).any(|y| canvas.pixel(x, y) != 0)).collect();
        (columns[0], columns[columns.len() - 1])
    }

    #[test]
    fn a_text_starts_at_the_edge_it_is_read_from() {
        let font = Font::new(16.0, Weight::Regular).unwrap();
        let row = Area::new(0.0, 0.0, 300.0, 30.0);
        let mut latin = Canvas::new(300, 30).unwrap();
        latin.text("Share", &font, 0xff00_0000, row, Align::Start);
        assert!(ink(&mut latin).0 < 5);
        let mut hebrew = Canvas::new(300, 30).unwrap();
        hebrew.text("שיתוף", &font, 0xff00_0000, row, Align::Start);
        assert!(ink(&mut hebrew).1 > 290);
    }
}
