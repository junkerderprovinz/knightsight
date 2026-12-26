//! The overlay's own connection and the windows it draws in: override-redirect windows the
//! window manager leaves alone. Where a compositor runs they are see-through; without one a
//! mark is cut to the shape of its picture instead.

use std::borrow::Cow;

use x11rb::connection::Connection;
use x11rb::image::{BitsPerPixel, Image, ImageOrder, ScanlinePad};
use x11rb::protocol::shape::{ConnectionExt as _, SK, SO};
use x11rb::protocol::xproto::{
    AtomEnum, ChangeWindowAttributesAux, ClipOrdering, ColormapAlloc, ConfigureWindowAux, ConnectionExt as _, CreateGCAux, CreateWindowAux, EventMask,
    PropMode, Rectangle, StackMode, VisualClass, Window, WindowClass,
};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;
use x11rb::{COPY_DEPTH_FROM_PARENT, COPY_FROM_PARENT, NONE};

use knightsight_desk::Shot;

use super::paint::Canvas;
use crate::Rect;
use crate::colour::Rgb;
use crate::surface::Cursor;

// Glyphs of the standard cursor font.
const LEFT_PTR: u16 = 68;
const CROSSHAIR: u16 = 34;
const HAND: u16 = 60;

pub struct Screen {
    pub conn: RustConnection,
    pub root: Window,
    pub size: (i32, i32),
    /// The 32-bit visual and its colormap where a compositor blends windows.
    argb: Option<(u32, u32)>,
    cursors: [u32; 3],
    /// The keyboard mapping: the first keycode, keysyms per keycode and the keysyms.
    keymap: (u8, usize, Vec<u32>),
}

/// One of the overlay's windows and what it last showed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Layer {
    pub id: Window,
    argb: bool,
    pub shown: bool,
    pub bounds: Rect,
}

impl Screen {
    pub fn open() -> Option<Screen> {
        let (conn, number) = x11rb::connect(None).ok()?;
        let screen = conn.setup().roots[number].clone();
        let manager = conn.intern_atom(false, format!("_NET_WM_CM_S{number}").as_bytes()).ok()?.reply().ok()?.atom;
        let composited = conn.get_selection_owner(manager).ok()?.reply().ok()?.owner != NONE;
        let visual = screen
            .allowed_depths
            .iter()
            .filter(|d| d.depth == 32)
            .flat_map(|d| &d.visuals)
            .find(|v| v.class == VisualClass::TRUE_COLOR)
            .map(|v| v.visual_id)
            .filter(|_| composited);
        let argb = match visual {
            Some(visual) => {
                let colormap = conn.generate_id().ok()?;
                conn.create_colormap(ColormapAlloc::NONE, colormap, screen.root, visual).ok()?;
                Some((visual, colormap))
            }
            None => None,
        };
        let font = conn.generate_id().ok()?;
        conn.open_font(font, b"cursor").ok()?;
        let mut cursors = [0; 3];
        for (cursor, glyph) in cursors.iter_mut().zip([LEFT_PTR, CROSSHAIR, HAND]) {
            *cursor = conn.generate_id().ok()?;
            conn.create_glyph_cursor(*cursor, font, font, glyph, glyph + 1, 0, 0, 0, 0xFFFF, 0xFFFF, 0xFFFF).ok()?;
        }
        let size = (screen.width_in_pixels.into(), screen.height_in_pixels.into());
        let setup = conn.setup();
        let first = setup.min_keycode;
        let map = conn.get_keyboard_mapping(first, setup.max_keycode - first + 1).ok()?.reply().ok()?;
        let keymap = (first, usize::from(map.keysyms_per_keycode.max(1)), map.keysyms);
        Some(Screen { conn, root: screen.root, size, argb, cursors, keymap })
    }

    pub fn composited(&self) -> bool {
        self.argb.is_some()
    }

    /// A window over everything that the window manager leaves alone. `input` names the
    /// events it hears; one that hears none lets every click through to what lies below.
    pub fn layer(&self, argb: bool, input: EventMask) -> Layer {
        let argb = argb && self.argb.is_some();
        let id = self.conn.generate_id().unwrap_or(NONE);
        let mut aux = CreateWindowAux::new().override_redirect(1).background_pixel(0).border_pixel(0).event_mask(input);
        let (depth, visual) = match self.argb.filter(|_| argb) {
            Some((visual, colormap)) => {
                aux = aux.colormap(colormap);
                (32, visual)
            }
            None => (COPY_DEPTH_FROM_PARENT, COPY_FROM_PARENT),
        };
        let _ = self.conn.create_window(depth, id, self.root, 0, 0, 1, 1, 0, WindowClass::INPUT_OUTPUT, visual, &aux);
        if input == EventMask::NO_EVENT {
            let _ = self.conn.shape_rectangles(SO::SET, SK::INPUT, ClipOrdering::UNSORTED, id, 0, 0, &[]);
        }
        let kind = self.atom("_NET_WM_WINDOW_TYPE");
        let notification = self.atom("_NET_WM_WINDOW_TYPE_NOTIFICATION");
        let _ = self.conn.change_property32(PropMode::REPLACE, id, kind, AtomEnum::ATOM, &[notification]);
        let _ = self.conn.change_property32(PropMode::REPLACE, id, self.atom("_NET_WM_PID"), AtomEnum::CARDINAL, &[std::process::id()]);
        Layer { id, argb, shown: false, bounds: Rect::default() }
    }

    /// A window that sees every click and shows nothing, for the window picker.
    pub fn catcher(&self) -> Window {
        let id = self.conn.generate_id().unwrap_or(NONE);
        let events = EventMask::BUTTON_PRESS | EventMask::BUTTON_RELEASE | EventMask::POINTER_MOTION | EventMask::KEY_PRESS;
        let aux = CreateWindowAux::new().override_redirect(1).event_mask(events).cursor(self.cursors[1]);
        let (width, height) = (self.size.0 as u16, self.size.1 as u16);
        let _ = self.conn.create_window(0, id, self.root, 0, 0, width, height, 0, WindowClass::INPUT_ONLY, COPY_FROM_PARENT, &aux);
        id
    }

    /// The plain keysym of a key, which for a letter is its lower case.
    pub fn keysym(&self, code: u8) -> u32 {
        let (first, per, keysyms) = &self.keymap;
        keysyms.get(usize::from(code.wrapping_sub(*first)) * per).copied().unwrap_or(0)
    }

    fn atom(&self, name: &str) -> u32 {
        self.conn.intern_atom(false, name.as_bytes()).ok().and_then(|c| c.reply().ok()).map_or(NONE, |r| r.atom)
    }

    pub fn place(&self, layer: &mut Layer, bounds: Rect) {
        if layer.bounds != bounds {
            let aux = ConfigureWindowAux::new().x(bounds.x).y(bounds.y).width(bounds.width.max(1) as u32).height(bounds.height.max(1) as u32);
            let _ = self.conn.configure_window(layer.id, &aux);
            layer.bounds = bounds;
        }
    }

    pub fn paint(&self, layer: &Layer, colour: Rgb) {
        let pixel = (u32::from(colour.0) << 16) | (u32::from(colour.1) << 8) | u32::from(colour.2);
        let _ = self.conn.change_window_attributes(layer.id, &ChangeWindowAttributesAux::new().background_pixel(pixel));
        let _ = self.conn.clear_area(false, layer.id, 0, 0, 0, 0);
    }

    pub fn show(&self, layer: &mut Layer) {
        if !layer.shown {
            let _ = self.conn.map_window(layer.id);
            layer.shown = true;
        }
    }

    pub fn hide(&self, layer: &mut Layer) {
        if layer.shown {
            let _ = self.conn.unmap_window(layer.id);
            layer.shown = false;
        }
    }

    /// Hands the canvas to the layer at this spot, faded by `alpha`. Without a compositor the
    /// layer is cut to where the picture is mostly opaque.
    pub fn push(&self, layer: &mut Layer, canvas: &Canvas, at: (i32, i32), alpha: u8) {
        self.place(layer, Rect::new(at.0, at.1, canvas.width, canvas.height));
        let pixels = canvas.bgra(if layer.argb { alpha } else { 255 });
        if !layer.argb {
            let rects = opaque_runs(&pixels, canvas.width, if alpha < 128 { 256 } else { 128 });
            let _ = self.conn.shape_rectangles(SO::SET, SK::BOUNDING, ClipOrdering::UNSORTED, layer.id, 0, 0, &rects);
        }
        self.put(layer, canvas.width, canvas.height, pixels, (0, 0));
        self.show(layer);
    }

    /// Writes blue, green, red and alpha bytes into the layer at a spot inside it.
    pub fn put(&self, layer: &Layer, width: i32, height: i32, bgra: Vec<u8>, at: (i32, i32)) {
        let depth = if layer.argb { 32 } else { self.conn.setup().roots[0].root_depth };
        let Ok(image) = Image::new(width as u16, height as u16, ScanlinePad::Pad32, depth, BitsPerPixel::B32, ImageOrder::LsbFirst, Cow::Owned(bgra)) else { return };
        let Ok(gc) = self.conn.generate_id() else { return };
        let _ = self.conn.create_gc(gc, layer.id, &CreateGCAux::new());
        let _ = image.put(&self.conn, layer.id, gc, at.0 as i16, at.1 as i16);
        let _ = self.conn.free_gc(gc);
    }

    /// Lets clicks through wherever the canvas left the layer clear.
    pub fn take_clicks_where_drawn(&self, layer: &Layer, canvas: &Canvas) {
        let rects = opaque_runs(&canvas.bgra(255), canvas.width, 1);
        let _ = self.conn.shape_rectangles(SO::SET, SK::INPUT, ClipOrdering::UNSORTED, layer.id, 0, 0, &rects);
    }

    pub fn stack_above(&self, id: Window, sibling: Option<Window>) {
        let aux = match sibling {
            Some(sibling) => ConfigureWindowAux::new().sibling(sibling).stack_mode(StackMode::ABOVE),
            None => ConfigureWindowAux::new().stack_mode(StackMode::ABOVE),
        };
        let _ = self.conn.configure_window(id, &aux);
    }

    pub fn set_cursor(&self, id: Window, cursor: Cursor) {
        let glyph = match cursor {
            Cursor::Arrow => self.cursors[0],
            Cursor::Cross => self.cursors[1],
            Cursor::Hand => self.cursors[2],
        };
        let _ = self.conn.change_window_attributes(id, &ChangeWindowAttributesAux::new().cursor(glyph));
    }

    pub fn destroy(&self, id: Window) {
        let _ = self.conn.destroy_window(id);
    }

    pub fn flush(&self) {
        let _ = self.conn.flush();
    }
}

/// The premultiplied picture laid over a still of what lies below it.
pub fn over(bgra: &[u8], still: &Shot) -> Vec<u8> {
    bgra.as_chunks::<4>()
        .0
        .iter()
        .zip(still.pixels.as_chunks::<3>().0)
        .flat_map(|(&[b, g, r, a], &[sr, sg, sb])| {
            let under = |top: u8, below: u8| (u32::from(top) + u32::from(below) * (255 - u32::from(a)) / 255) as u8;
            [under(b, sb), under(g, sg), under(r, sr), 255]
        })
        .collect()
}

/// The rows of pixels whose alpha reaches `threshold`, as rectangles one pixel high.
fn opaque_runs(bgra: &[u8], width: i32, threshold: u16) -> Vec<Rectangle> {
    let mut found = Vec::new();
    for (y, row) in bgra.chunks(4 * width as usize).enumerate() {
        let mut start = None;
        for x in 0..=width as usize {
            let solid = x < width as usize && u16::from(row[4 * x + 3]) >= threshold;
            match (solid, start) {
                (true, None) => start = Some(x),
                (false, Some(from)) => {
                    found.push(Rectangle { x: from as i16, y: y as i16, width: (x - from) as u16, height: 1 });
                    start = None;
                }
                _ => {}
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shape_keeps_the_runs_of_opaque_pixels() {
        let clear = [0, 0, 0, 0];
        let solid = [9, 9, 9, 255];
        let pixels: Vec<u8> = [clear, solid, solid, clear, solid, clear].concat();
        let runs: Vec<_> = opaque_runs(&pixels, 3, 128).iter().map(|r| (r.x, r.y, r.width, r.height)).collect();
        assert_eq!(runs, [(1, 0, 2, 1), (1, 1, 1, 1)]);
    }

    #[test]
    fn a_picture_over_the_still_lets_it_through_where_it_is_clear() {
        let still = Shot { width: 2, height: 1, pixels: vec![10, 20, 30, 10, 20, 30] };
        let out = over(&[0, 0, 0, 0, 255, 0, 0, 255], &still);
        assert_eq!(out, [30, 20, 10, 255, 255, 0, 0, 255]);
    }
}
