//! The pickers. A window on the Mac never spans two screens, so each screen gets a clear sheet
//! of its own that takes the person's clicks and keys. The window picker outlines the window
//! under the pointer, the region picker dims the screens around the dragged rectangle, and the
//! screen picker dims each screen with a hint in its middle.

use std::collections::HashMap;
use std::collections::hash_map::Entry;

use knightsight_desk::macos::{density_at, open_windows, screens};
use objc2::MainThreadMarker;

use super::window::{Layer, SCREEN_SAVER};
use crate::colour::{ACCENT, BLACK, Theme, WHITE};
use crate::draw::{self, Fonts};
use crate::glow::edges;
use crate::picking::{self, Drag, around};
use crate::{Pick, Picked, Rect};

/// How much of the black over the screens shows around a region being dragged.
const SHADE: f32 = 0.4;

enum Kind {
    Window { outline: [Layer; 4], windows: Vec<(isize, Rect)>, lit: Option<usize> },
    Region { shades: Vec<[Layer; 4]>, outline: [Layer; 4], drag: Drag },
    Screen { hint: String, lit: Option<usize>, fonts: HashMap<u32, Fonts>, theme: Theme, drawn: bool },
}

pub struct Picker {
    kind: Kind,
    sheets: Vec<(Layer, Rect)>,
}

/// Layers that lie over the sheets and let the mouse through to them.
fn over_sheets(mtm: MainThreadMarker) -> [Layer; 4] {
    [(); 4].map(|_| {
        let layer = Layer::new(false, mtm);
        layer.level(SCREEN_SAVER + 1);
        layer
    })
}

impl Picker {
    pub fn open(kind: Pick, theme: Theme, at: (i32, i32), mtm: MainThreadMarker) -> Picker {
        let areas = screens();
        let sheets = areas
            .iter()
            .map(|&area| {
                let mut sheet = Layer::new(true, mtm);
                sheet.level(SCREEN_SAVER);
                sheet.place(area);
                (sheet, area)
            })
            .collect();
        let kind = match kind {
            Pick::Window => {
                let mut outline = over_sheets(mtm);
                outline.iter_mut().for_each(|edge| edge.paint(ACCENT, 1.0));
                let windows = open_windows().into_iter().map(|w| (w.handle, w.bounds)).collect();
                Kind::Window { outline, windows, lit: None }
            }
            Pick::Region => {
                let shades = areas
                    .iter()
                    .map(|_| {
                        let mut strips = over_sheets(mtm);
                        strips.iter_mut().for_each(|strip| strip.paint(BLACK, SHADE));
                        strips
                    })
                    .collect();
                let mut outline = over_sheets(mtm);
                outline.iter_mut().for_each(|edge| edge.paint(WHITE, 1.0));
                Kind::Region { shades, outline, drag: Drag::default() }
            }
            Pick::Screen { hint } => Kind::Screen { hint, lit: None, fonts: HashMap::new(), theme, drawn: false },
        };
        let mut picker = Picker { kind, sheets };
        picker.hover(at);
        for (sheet, area) in &mut picker.sheets {
            sheet.show();
            if area.contains(at.0, at.1) {
                sheet.make_key();
            }
        }
        picker.shade();
        picker
    }

    pub fn owns(&self, number: isize) -> bool {
        self.sheets.iter().any(|(sheet, _)| sheet.number() == number)
    }

    /// Whether the pointer shows as a crosshair over the sheets.
    pub fn crosshair(&self) -> bool {
        matches!(self.kind, Kind::Region { .. })
    }

    pub fn press(&mut self, at: (i32, i32)) {
        if let Kind::Region { drag, .. } = &mut self.kind {
            drag.press(at);
        }
    }

    /// What the picker closed with, once a release ends it. Picked on release, so the button
    /// coming up lands on the picker and not on the window it picked.
    pub fn release(&mut self, at: (i32, i32)) -> Option<Option<Picked>> {
        match &mut self.kind {
            Kind::Window { windows, lit, .. } => lit.map(|i| Some(Picked::Window(windows[i].0))),
            Kind::Region { drag, .. } if drag.is_active() => Some(drag.release(at).map(Picked::Region)),
            Kind::Region { .. } => None,
            Kind::Screen { .. } => {
                let areas: Vec<Rect> = self.sheets.iter().map(|&(_, r)| r).collect();
                Some(picking::under(&areas, at).map(|i| Picked::Screen { number: i + 1, area: areas[i] }))
            }
        }
    }

    pub fn hover(&mut self, at: (i32, i32)) {
        match &mut self.kind {
            Kind::Window { outline, windows, lit } => {
                let areas: Vec<Rect> = windows.iter().map(|&(_, r)| r).collect();
                let under = picking::under(&areas, at);
                if under == *lit {
                    return;
                }
                *lit = under;
                match under {
                    Some(i) => {
                        let (r, width) = (areas[i], 4);
                        let inside = Rect::new(r.x + width, r.y + width, r.width - 2 * width, r.height - 2 * width);
                        for (edge, strip) in outline.iter_mut().zip(edges(inside, width)) {
                            edge.place(strip);
                            edge.show();
                        }
                    }
                    None => outline.iter_mut().for_each(Layer::hide),
                }
            }
            Kind::Region { drag, .. } => {
                if drag.move_to(at) {
                    self.shade();
                }
            }
            Kind::Screen { hint, lit, fonts, theme, drawn } => {
                let areas: Vec<Rect> = self.sheets.iter().map(|&(_, r)| r).collect();
                let under = picking::under(&areas, at);
                if under == *lit && *drawn {
                    return;
                }
                (*lit, *drawn) = (under, true);
                for (i, (sheet, area)) in self.sheets.iter_mut().enumerate() {
                    let k = density_at(*area) as f32;
                    let fonts = match fonts.entry(k.to_bits()) {
                        Entry::Occupied(e) => e.into_mut(),
                        Entry::Vacant(e) => match Fonts::new(k) {
                            Some(made) => e.insert(made),
                            None => return,
                        },
                    };
                    let pixels = Rect::new(0, 0, (area.width as f32 * k).round() as i32, (area.height as f32 * k).round() as i32);
                    if let Some(canvas) = draw::screen(pixels, hint, under == Some(i), fonts, *theme) {
                        sheet.push(&canvas, (area.x, area.y), k, 1.0);
                    }
                }
            }
        }
    }

    /// Dims every screen around the region being dragged and outlines it.
    fn shade(&mut self) {
        let Kind::Region { shades, outline, drag } = &mut self.kind else { return };
        let selection = drag.selection;
        for ((_, screen), strips) in self.sheets.iter().zip(shades.iter_mut()) {
            for (strip, r) in strips.iter_mut().zip(around(*screen, selection)) {
                if r.is_empty() {
                    strip.hide();
                } else {
                    strip.place(r);
                    strip.show();
                }
            }
        }
        let width = 2;
        let inside = Rect::new(selection.x + width, selection.y + width, selection.width - 2 * width, selection.height - 2 * width);
        for (edge, strip) in outline.iter_mut().zip(edges(inside, width)) {
            if inside.is_empty() {
                edge.hide();
            } else {
                edge.place(strip);
                edge.show();
            }
        }
    }
}
