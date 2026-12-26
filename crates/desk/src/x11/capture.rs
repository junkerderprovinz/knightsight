//! Pictures of the share. A window kept drawing through Composite has its own picture even
//! while covered, so a look sees it as it is; without that, or for a region, the picture is
//! copied off the screen.

use x11rb::connection::Connection;
use x11rb::protocol::composite::{ConnectionExt as _, Redirect};
use x11rb::protocol::xproto::{ConnectionExt as _, Drawable, ImageFormat, ImageOrder, Window};

use super::display::X;
use crate::geometry::Rect;
use crate::{Refusal, Shot};

/// Keeps w drawing into a picture of its own until [`stop_drawing`], even when covered.
pub(crate) fn keep_drawing(x: &X, w: Window) -> Window {
    let top = x.top(w);
    let _ = x.conn.composite_redirect_window(top, Redirect::AUTOMATIC).map(|c| c.ignore_error());
    top
}

pub(crate) fn stop_drawing(x: &X, top: Window) {
    let _ = x.conn.composite_unredirect_window(top, Redirect::AUTOMATIC).map(|c| c.ignore_error());
    let _ = x.conn.flush();
}

/// The window with the menus and tooltips it opened painted on top.
pub(crate) fn window(x: &X, w: Window) -> Result<Shot, Refusal> {
    let area = x.bounds(w).filter(|a| !a.is_empty()).ok_or_else(|| Refusal::new("The shared window has no size right now."))?;
    let mut shot = own_picture(x, w, area).or_else(|| image(x, w, Rect::new(0, 0, area.width, area.height))).ok_or_else(|| Refusal::new("The shared window cannot be read right now."))?;
    for popup in x.popups(w) {
        let Some(at) = x.bounds(popup) else { continue };
        if let Some(picture) = image(x, popup, Rect::new(0, 0, at.width, at.height)) {
            shot.paint(&picture, at.x - area.x, at.y - area.y);
        }
    }
    Ok(shot)
}

/// An area copied off the screen, with whatever shows there.
pub(crate) fn screen(x: &X, area: Rect) -> Result<Shot, Refusal> {
    image(x, x.root, area).ok_or_else(|| Refusal::new("The region lies off the screen."))
}

// The picture Composite keeps of the frame around w, cut to w. It exists only while the frame
// is redirected, by keep_drawing or by a compositor.
fn own_picture(x: &X, w: Window, area: Rect) -> Option<Shot> {
    let top = x.top(w);
    let (dx, dy) = x.origin(w, top)?;
    let pixmap = x.conn.generate_id().ok()?;
    x.conn.composite_name_window_pixmap(top, pixmap).ok()?.check().ok()?;
    let shot = image(x, pixmap, Rect::new(dx, dy, area.width, area.height));
    let _ = x.conn.free_pixmap(pixmap);
    shot
}

fn image(x: &X, drawable: Drawable, area: Rect) -> Option<Shot> {
    let reply = x.conn.get_image(ImageFormat::Z_PIXMAP, drawable, area.x as i16, area.y as i16, area.width as u16, area.height as u16, !0).ok()?.reply().ok()?;
    let setup = x.conn.setup();
    let bits = setup.pixmap_formats.iter().find(|f| f.depth == reply.depth).map(|f| f.bits_per_pixel)?;
    rgb(&reply.data, area.width as u32, area.height as u32, bits, setup.image_byte_order)
}

// Depths 24 and 32 both come as 32 bits a pixel, red in the third byte from the bottom.
fn rgb(data: &[u8], width: u32, height: u32, bits: u8, order: ImageOrder) -> Option<Shot> {
    let count = width as usize * height as usize;
    if bits != 32 || data.len() < count * 4 {
        return None;
    }
    let pixels = data[..count * 4]
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|&p| {
            let v = if order == ImageOrder::LSB_FIRST { u32::from_le_bytes(p) } else { u32::from_be_bytes(p) };
            [(v >> 16) as u8, (v >> 8) as u8, v as u8]
        })
        .collect();
    Some(Shot { width, height, pixels })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pixels_come_out_as_red_green_blue_in_either_byte_order() {
        let little = rgb(&[0x30, 0x20, 0x10, 0xFF], 1, 1, 32, ImageOrder::LSB_FIRST).unwrap();
        assert_eq!(little.pixels, [0x10, 0x20, 0x30]);
        let big = rgb(&[0xFF, 0x10, 0x20, 0x30], 1, 1, 32, ImageOrder::MSB_FIRST).unwrap();
        assert_eq!(big.pixels, [0x10, 0x20, 0x30]);
    }

    #[test]
    fn a_depth_other_than_thirty_two_bits_is_not_read() {
        assert_eq!(rgb(&[0; 2], 1, 1, 16, ImageOrder::LSB_FIRST), None);
    }
}
