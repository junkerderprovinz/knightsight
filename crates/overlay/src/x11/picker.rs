//! The pickers. The window picker lays a window that shows nothing over the screen and lights
//! the window under the pointer; the region and screen pickers show a still picture of the
//! screen, which needs no compositor to dim.

use std::collections::HashMap;
use std::collections::hash_map::Entry;

use knightsight_desk::Shot;
use knightsight_desk::x11::{X11Desk, open_windows, screens};
use x11rb::protocol::Event;
use x11rb::protocol::xproto::{ConnectionExt as _, EventMask, GrabMode, Window};
use x11rb::CURRENT_TIME;

use super::window::{Layer, Screen, over};
use crate::colour::{ACCENT, Theme};
use crate::draw::{self, Fonts};
use crate::glow::edges;
use crate::picking::{self, Drag};
use crate::{Pick, Picked, Rect};

const ESCAPE: u32 = 0xFF1B;
const LEFT: u8 = 1;
const RIGHT: u8 = 3;
/// How much of the screen shows through where the region picker dims it, out of 255.
const DIMMED: u32 = 153;

pub enum Picker {
    Window { catcher: Window, outline: [Layer; 4], windows: Vec<(isize, Rect)>, lit: Option<usize> },
    Region { layer: Layer, still: Shot, drag: Drag },
    Screen { screens: Vec<(Layer, Rect, Shot)>, hint: String, lit: Option<usize>, fonts: HashMap<u32, Fonts>, theme: Theme },
}

fn still(area: Rect) -> Option<Shot> {
    X11Desk::region(area, "", ()).shot().ok()
}

impl Picker {
    pub fn open(screen: &Screen, kind: Pick, theme: Theme, k: f32) -> Picker {
        let input = EventMask::BUTTON_PRESS | EventMask::BUTTON_RELEASE | EventMask::POINTER_MOTION | EventMask::KEY_PRESS;
        let mut picker = match kind {
            Pick::Window => {
                let outline = [(); 4].map(|_| screen.layer(false, EventMask::NO_EVENT));
                for edge in &outline {
                    screen.paint(edge, ACCENT);
                }
                let windows = open_windows().into_iter().map(|w| (w.handle, w.bounds)).collect();
                Picker::Window { catcher: screen.catcher(), outline, windows, lit: None }
            }
            Pick::Region => {
                let whole = Rect::new(0, 0, screen.size.0, screen.size.1);
                let still = still(whole).unwrap_or(Shot { width: 0, height: 0, pixels: Vec::new() });
                let mut layer = screen.layer(false, input);
                screen.place(&mut layer, whole);
                screen.set_cursor(layer.id, crate::surface::Cursor::Cross);
                screen.put(&layer, still.width as i32, still.height as i32, dimmed(&still, Rect::new(0, 0, still.width as i32, still.height as i32), Rect::default()), (0, 0));
                Picker::Region { layer, still, drag: Drag::default() }
            }
            Pick::Screen { hint } => {
                let screens = screens()
                    .into_iter()
                    .filter_map(|area| {
                        let mut layer = screen.layer(false, input);
                        screen.place(&mut layer, area);
                        screen.set_cursor(layer.id, crate::surface::Cursor::Hand);
                        Some((layer, area, still(area)?))
                    })
                    .collect();
                Picker::Screen { screens, hint, lit: None, fonts: HashMap::new(), theme }
            }
        };
        let (x, y) = pointer(screen);
        picker.hover(screen, (x, y), k);
        let first = picker.windows().first().copied();
        for id in picker.windows() {
            let _ = screen.conn.map_window(id);
            screen.stack_above(id, None);
        }
        if let Some(first) = first {
            screen.flush();
            let _ = screen.conn.grab_keyboard(false, first, CURRENT_TIME, GrabMode::ASYNC, GrabMode::ASYNC);
        }
        screen.flush();
        picker
    }

    /// The windows that take the person's input.
    fn windows(&self) -> Vec<Window> {
        match self {
            Picker::Window { catcher, .. } => vec![*catcher],
            Picker::Region { layer, .. } => vec![layer.id],
            Picker::Screen { screens, .. } => screens.iter().map(|(layer, _, _)| layer.id).collect(),
        }
    }

    pub fn close(&self, screen: &Screen) {
        let _ = screen.conn.ungrab_keyboard(CURRENT_TIME);
        let mut all = self.windows();
        if let Picker::Window { outline, .. } = self {
            all.extend(outline.iter().map(|edge| edge.id));
        }
        for id in all {
            screen.destroy(id);
        }
        screen.flush();
    }

    /// What the picker closed with, once an event ends it.
    pub fn handle(&mut self, screen: &Screen, event: &Event, k: f32) -> Option<Option<Picked>> {
        match event {
            Event::MotionNotify(motion) => {
                self.hover(screen, (motion.root_x.into(), motion.root_y.into()), k);
                None
            }
            Event::ButtonPress(press) if press.detail == RIGHT => Some(None),
            Event::ButtonPress(press) if press.detail == LEFT => {
                if let Picker::Region { drag, .. } = self {
                    drag.press((press.root_x.into(), press.root_y.into()));
                }
                None
            }
            // Picked on release, so the button coming up lands on the picker and not on the window it picked.
            Event::ButtonRelease(release) if release.detail == LEFT => {
                let at = (release.root_x.into(), release.root_y.into());
                match self {
                    Picker::Window { windows, lit, .. } => lit.map(|i| Some(Picked::Window(windows[i].0))),
                    Picker::Region { drag, .. } if drag.is_active() => Some(drag.release(at).map(Picked::Region)),
                    Picker::Region { .. } => None,
                    Picker::Screen { screens, .. } => {
                        let areas: Vec<Rect> = screens.iter().map(|&(_, r, _)| r).collect();
                        Some(picking::under(&areas, at).map(|i| Picked::Screen { number: i + 1, area: areas[i] }))
                    }
                }
            }
            Event::KeyPress(key) if screen.keysym(key.detail) == ESCAPE => Some(None),
            _ => None,
        }
    }

    fn hover(&mut self, screen: &Screen, at: (i32, i32), k: f32) {
        match self {
            Picker::Window { outline, windows, lit, catcher } => {
                let areas: Vec<Rect> = windows.iter().map(|&(_, r)| r).collect();
                let under = picking::under(&areas, at);
                if under == *lit {
                    return;
                }
                *lit = under;
                match under {
                    Some(i) => {
                        let r = areas[i];
                        let width = (4.0 * k).round() as i32;
                        let inside = Rect::new(r.x + width, r.y + width, r.width - 2 * width, r.height - 2 * width);
                        for (edge, strip) in outline.iter_mut().zip(edges(inside, width)) {
                            screen.place(edge, strip);
                            screen.show(edge);
                            screen.stack_above(edge.id, Some(*catcher));
                        }
                    }
                    None => outline.iter_mut().for_each(|edge| screen.hide(edge)),
                }
            }
            Picker::Region { layer, still, drag } => {
                let before = drag.selection;
                if !drag.move_to(at) || still.pixels.is_empty() {
                    return;
                }
                let whole = Rect::new(0, 0, still.width as i32, still.height as i32);
                for r in [before, drag.selection] {
                    let r = Rect::new(r.x - 4, r.y - 4, r.width + 8, r.height + 8).intersect(whole);
                    if !r.is_empty() {
                        screen.put(layer, r.width, r.height, dimmed(still, r, drag.selection), (r.x, r.y));
                    }
                }
            }
            Picker::Screen { screens, hint, lit, fonts, theme } => {
                let areas: Vec<Rect> = screens.iter().map(|&(_, r, _)| r).collect();
                let under = picking::under(&areas, at);
                if under == *lit && !fonts.is_empty() {
                    return;
                }
                *lit = under;
                let fonts = match fonts.entry(k.to_bits()) {
                    Entry::Occupied(e) => e.into_mut(),
                    Entry::Vacant(e) => match Fonts::new(k) {
                        Some(made) => e.insert(made),
                        None => return,
                    },
                };
                for (i, (layer, area, still)) in screens.iter().enumerate() {
                    if let Some(canvas) = draw::screen(*area, hint, under == Some(i), fonts, *theme) {
                        screen.put(layer, canvas.width, canvas.height, over(&canvas.bgra(255), still), (0, 0));
                    }
                }
            }
        }
        screen.flush();
    }
}

fn pointer(screen: &Screen) -> (i32, i32) {
    screen.conn.query_pointer(screen.root).ok().and_then(|c| c.reply().ok()).map_or((0, 0), |p| (p.root_x.into(), p.root_y.into()))
}

/// The part `r` of the still, dimmed outside the selection, which gets a white edge.
fn dimmed(still: &Shot, r: Rect, selection: Rect) -> Vec<u8> {
    let inner = Rect::new(selection.x + 2, selection.y + 2, selection.width - 4, selection.height - 4);
    let mut out = Vec::with_capacity((r.width * r.height * 4) as usize);
    for y in r.y..r.bottom() {
        for x in r.x..r.right() {
            let i = 3 * (y as usize * still.width as usize + x as usize);
            let [red, green, blue] = [still.pixels[i], still.pixels[i + 1], still.pixels[i + 2]];
            let pixel = if !selection.contains(x, y) {
                let dim = |v: u8| (u32::from(v) * (255 - DIMMED) / 255) as u8;
                [dim(blue), dim(green), dim(red)]
            } else if inner.contains(x, y) {
                [blue, green, red]
            } else {
                [255, 255, 255]
            };
            out.extend([pixel[0], pixel[1], pixel[2], 255]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_region_picker_dims_all_but_the_selection_and_edges_it_in_white() {
        let still = Shot { width: 10, height: 10, pixels: vec![200; 300] };
        let out = dimmed(&still, Rect::new(0, 0, 10, 10), Rect::new(2, 2, 6, 6));
        let at = |x: usize, y: usize| out[4 * (y * 10 + x)];
        assert_eq!(at(0, 0), 80);
        assert_eq!(at(2, 2), 255);
        assert_eq!(at(5, 5), 200);
    }
}
