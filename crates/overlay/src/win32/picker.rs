//! The pickers: a layer over every screen that closes with what was picked, or with nothing on
//! Escape or the right button.

use std::collections::HashMap;
use std::collections::hash_map::Entry;

use knightsight_desk::win32::{open_windows, screens};
use windows::Win32::Foundation::{COLORREF, HWND, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{BeginPaint, CreateSolidBrush, DeleteObject, EndPaint, FillRect, InvalidateRect, PAINTSTRUCT};
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, SetFocus, VK_ESCAPE};
use windows::Win32::UI::WindowsAndMessaging::*;

use super::window::{self, OVERLAY};
use crate::colour::{ACCENT, BLACK, Rgb, Theme, WHITE};
use crate::draw::{self, Fonts};
use crate::glow::edges;
use crate::picking::{self, Drag};
use crate::{Pick, Picked, Rect};

/// Drawn where the selection is, so that part of the dimmed layer shows the screen as it is.
const CUT_OUT: Rgb = Rgb(255, 0, 255);

pub enum Picker {
    Window { cover: HWND, outline: [HWND; 4], windows: Vec<(isize, Rect)>, lit: Option<usize> },
    Region { cover: HWND, origin: (i32, i32), drag: Drag },
    Screen { screens: Vec<(HWND, Rect)>, hint: String, lit: Option<usize>, fonts: HashMap<u32, Fonts>, theme: Theme },
}

impl Picker {
    pub fn open(kind: Pick, theme: Theme) -> Picker {
        let mut picker = match kind {
            Pick::Window => {
                let cover = cover();
                let _ = unsafe { SetLayeredWindowAttributes(cover, COLORREF(0), 1, LWA_ALPHA) };
                let outline = [(); 4].map(|_| window::edge());
                for h in outline {
                    window::paint_edge(h, ACCENT.bgr());
                    window::set_topmost(h, true);
                }
                let windows = open_windows().into_iter().map(|w| (w.handle, w.bounds)).collect();
                Picker::Window { cover, outline, windows, lit: None }
            }
            Pick::Region => {
                let cover = cover();
                let _ = unsafe { SetLayeredWindowAttributes(cover, COLORREF(CUT_OUT.bgr()), 102, LWA_ALPHA | LWA_COLORKEY) };
                let all = window::virtual_screen();
                Picker::Region { cover, origin: (all.x, all.y), drag: Drag::default() }
            }
            Pick::Screen { hint } => {
                let screens = screens()
                    .into_iter()
                    .map(|area| {
                        let h = window::create(OVERLAY, WS_EX_LAYERED | WS_EX_TOPMOST);
                        (h, area)
                    })
                    .collect();
                Picker::Screen { screens, hint, lit: None, fonts: HashMap::new(), theme }
            }
        };
        picker.hover(window::cursor());
        if let Some(&first) = picker.windows().first() {
            for h in picker.windows() {
                window::show(h);
            }
            unsafe {
                let _ = SetForegroundWindow(first);
                let _ = SetFocus(Some(first));
            }
        }
        picker
    }

    /// The windows that take the person's input.
    pub fn windows(&self) -> Vec<HWND> {
        match self {
            Picker::Window { cover, .. } | Picker::Region { cover, .. } => vec![*cover],
            Picker::Screen { screens, .. } => screens.iter().map(|&(h, _)| h).collect(),
        }
    }

    pub fn owns(&self, h: HWND) -> bool {
        self.windows().contains(&h)
    }

    pub fn close(&self) {
        let mut all = self.windows();
        if let Picker::Window { outline, .. } = self {
            all.extend(outline);
        }
        let _ = unsafe { ReleaseCapture() };
        for h in all {
            let _ = unsafe { DestroyWindow(h) };
        }
    }

    /// The answer to a message for one of the picker's windows, and once the picker is done,
    /// what it picked.
    pub fn handle(&mut self, h: HWND, message: u32, w: WPARAM) -> (Option<LRESULT>, Option<Option<Picked>>) {
        let at = window::cursor();
        match message {
            WM_MOUSEMOVE => {
                self.hover(at);
                (Some(LRESULT(0)), None)
            }
            WM_LBUTTONDOWN => {
                if let Picker::Region { drag, .. } = self {
                    drag.press(at);
                    unsafe { SetCapture(h) };
                }
                (Some(LRESULT(0)), None)
            }
            // Picked on release, so the button coming up lands on the picker and not on the window it picked.
            WM_LBUTTONUP => {
                let picked = match self {
                    Picker::Window { windows, lit, .. } => match lit {
                        Some(i) => Some(Picked::Window(windows[*i].0)),
                        None => return (Some(LRESULT(0)), None),
                    },
                    Picker::Region { drag, .. } if drag.is_active() => drag.release(at).map(Picked::Region),
                    Picker::Region { .. } => return (Some(LRESULT(0)), None),
                    Picker::Screen { screens, .. } => {
                        let areas: Vec<Rect> = screens.iter().map(|&(_, r)| r).collect();
                        picking::under(&areas, at).map(|i| Picked::Screen { number: i + 1, area: areas[i] })
                    }
                };
                (Some(LRESULT(0)), Some(picked))
            }
            WM_RBUTTONDOWN => (Some(LRESULT(0)), Some(None)),
            WM_KEYDOWN if w.0 == usize::from(VK_ESCAPE.0) => (Some(LRESULT(0)), Some(None)),
            WM_SETCURSOR => {
                window::set_cursor(if matches!(self, Picker::Screen { .. }) { IDC_HAND } else { IDC_CROSS });
                (Some(LRESULT(1)), None)
            }
            WM_ERASEBKGND => (Some(LRESULT(1)), None),
            WM_PAINT => {
                self.paint(h);
                (Some(LRESULT(0)), None)
            }
            _ => (None, None),
        }
    }

    fn hover(&mut self, at: (i32, i32)) {
        match self {
            Picker::Window { outline, windows, lit, .. } => {
                let areas: Vec<Rect> = windows.iter().map(|&(_, r)| r).collect();
                let under = picking::under(&areas, at);
                if under == *lit {
                    return;
                }
                *lit = under;
                match under {
                    Some(i) => {
                        let r = areas[i];
                        let width = (4.0 * window::scale_of(r)).round() as i32;
                        let inside = Rect::new(r.x + width, r.y + width, r.width - 2 * width, r.height - 2 * width);
                        for (h, strip) in outline.iter().zip(edges(inside, width)) {
                            window::place(*h, strip);
                        }
                    }
                    None => outline.iter().for_each(|&h| window::hide(h)),
                }
            }
            Picker::Region { cover, origin, drag } => {
                let before = drag.selection;
                if drag.move_to(at) {
                    for r in [before, drag.selection] {
                        let r = RECT { left: r.x - origin.0 - 4, top: r.y - origin.1 - 4, right: r.right() - origin.0 + 4, bottom: r.bottom() - origin.1 + 4 };
                        let _ = unsafe { InvalidateRect(Some(*cover), Some(&r), false) };
                    }
                }
            }
            Picker::Screen { screens, hint, lit, fonts, theme } => {
                let areas: Vec<Rect> = screens.iter().map(|&(_, r)| r).collect();
                let under = picking::under(&areas, at);
                if under == *lit && !fonts.is_empty() {
                    return;
                }
                *lit = under;
                for (i, &(h, area)) in screens.iter().enumerate() {
                    let k = window::scale_of(area);
                    let fonts = match fonts.entry(k.to_bits()) {
                        Entry::Occupied(e) => e.into_mut(),
                        Entry::Vacant(e) => match Fonts::new(k) {
                            Some(made) => e.insert(made),
                            None => continue,
                        },
                    };
                    if let Some(mut canvas) = draw::screen(area, hint, under == Some(i), fonts, *theme) {
                        canvas.push(h, (area.x, area.y), 255);
                    }
                }
            }
        }
    }

    fn paint(&self, h: HWND) {
        let mut paint = PAINTSTRUCT::default();
        let dc = unsafe { BeginPaint(h, &mut paint) };
        if let Picker::Region { origin, drag, .. } = self {
            let fill = |r: RECT, colour: Rgb| unsafe {
                let brush = CreateSolidBrush(COLORREF(colour.bgr()));
                FillRect(dc, &r, brush);
                let _ = DeleteObject(brush.into());
            };
            fill(paint.rcPaint, BLACK);
            let s = drag.selection;
            if !s.is_empty() {
                let (x, y) = (s.x - origin.0, s.y - origin.1);
                let r = |x: i32, y: i32, width: i32, height: i32| RECT { left: x, top: y, right: x + width, bottom: y + height };
                fill(r(x, y, s.width, s.height), CUT_OUT);
                for strip in edges(Rect::new(x + 1, y + 1, s.width - 2, s.height - 2), 2) {
                    fill(r(strip.x, strip.y, strip.width, strip.height), WHITE);
                }
            }
        }
        let _ = unsafe { EndPaint(h, &paint) };
    }
}

/// One window over every screen, topmost, that takes every click.
fn cover() -> HWND {
    let h = window::create(OVERLAY, WS_EX_LAYERED | WS_EX_TOPMOST);
    let all = window::virtual_screen();
    let _ = unsafe { SetWindowPos(h, Some(HWND_TOPMOST), all.x, all.y, all.width, all.height, SWP_NOACTIVATE) };
    h
}
