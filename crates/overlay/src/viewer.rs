//! A window of KnightSight's own for a Wayland session, where nothing can be laid over the other
//! programs' windows. It shows a picture and reports the pointer and the keys on it in the
//! picture's pixels: the region picker shows a still of the screen in it, the pinboard a still
//! of the share. GTK runs on the app's main thread, so the window lives there and this side
//! only sends it pictures.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::Sender;

use gtk::prelude::*;
use gtk::{cairo, gdk, glib};

use crate::Rect;
use crate::surface::Cursor;

/// What the person did on the picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Input {
    Press { at: (i32, i32), button: u32, shift: bool },
    Moved((i32, i32)),
    Released { at: (i32, i32), button: u32 },
    Wheel { up: bool },
    /// A key as its keysym.
    Key(u32),
    /// The person closed the window.
    Closed,
}

/// Where the window goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Place {
    /// Over the whole screen that lies here among the screens, in logical units.
    Screen(Rect),
    /// A window of its own with this title, about as large as the picture in logical units.
    Window { title: String, size: (i32, i32) },
}

/// The window on the main thread, open for as long as this handle lives.
pub struct Viewer {
    id: u64,
}

struct Open {
    window: gtk::Window,
    area: gtk::DrawingArea,
    picture: Rc<RefCell<Option<cairo::ImageSurface>>>,
}

thread_local! {
    static OPEN: RefCell<HashMap<u64, Open>> = RefCell::new(HashMap::new());
}

fn on_main(job: impl FnOnce() + Send + 'static) {
    glib::MainContext::default().invoke(job);
}

fn with_open(id: u64, job: impl FnOnce(&Open)) {
    OPEN.with(|open| {
        if let Some(open) = open.borrow().get(&id) {
            job(open);
        }
    });
}

impl Viewer {
    /// Opens the window for pictures of `size`, which the input counts in.
    pub fn open(place: Place, size: (i32, i32), input: Sender<Input>) -> Viewer {
        static IDS: AtomicU64 = AtomicU64::new(1);
        let id = IDS.fetch_add(1, Ordering::Relaxed);
        on_main(move || {
            let open = build(id, &place, size, input);
            OPEN.with(|all| all.borrow_mut().insert(id, open));
        });
        Viewer { id }
    }

    /// Shows a picture of the size the window was opened for, four bytes a pixel in BGRx order.
    pub fn show(&self, bgrx: Vec<u8>, (width, height): (i32, i32)) {
        let id = self.id;
        on_main(move || {
            let Ok(picture) = cairo::ImageSurface::create_for_data(bgrx, cairo::Format::Rgb24, width, height, width * 4) else { return };
            with_open(id, |open| {
                *open.picture.borrow_mut() = Some(picture);
                open.area.queue_draw();
            });
        });
    }

    pub fn set_cursor(&self, cursor: Cursor) {
        let id = self.id;
        on_main(move || {
            with_open(id, |open| {
                let name = match cursor {
                    Cursor::Arrow => "default",
                    Cursor::Cross => "crosshair",
                    Cursor::Hand => "pointer",
                };
                if let Some(window) = open.area.window() {
                    window.set_cursor(gdk::Cursor::from_name(&window.display(), name).as_ref());
                }
            });
        });
    }

    /// Takes the window off the screen for a moment, or brings it back.
    pub fn set_shown(&self, shown: bool) {
        let id = self.id;
        on_main(move || with_open(id, |open| open.window.set_visible(shown)));
    }

    pub fn beep(&self) {
        on_main(|| {
            if let Some(display) = gdk::Display::default() {
                display.beep();
            }
        });
    }
}

impl Drop for Viewer {
    // Taken out of the list first, so the window's own close handler lets it go.
    fn drop(&mut self) {
        let id = self.id;
        on_main(move || {
            if let Some(open) = OPEN.with(|all| all.borrow_mut().remove(&id)) {
                open.window.close();
            }
        });
    }
}

fn build(id: u64, place: &Place, size: (i32, i32), input: Sender<Input>) -> Open {
    let window = gtk::Window::new(gtk::WindowType::Toplevel);
    let area = gtk::DrawingArea::new();
    let picture: Rc<RefCell<Option<cairo::ImageSurface>>> = Rc::default();
    area.set_can_focus(true);
    area.add_events(gdk::EventMask::BUTTON_PRESS_MASK | gdk::EventMask::BUTTON_RELEASE_MASK | gdk::EventMask::POINTER_MOTION_MASK | gdk::EventMask::SCROLL_MASK | gdk::EventMask::SMOOTH_SCROLL_MASK);

    let shown = Rc::clone(&picture);
    area.connect_draw(move |area, cr| {
        cr.set_source_rgb(0.0, 0.0, 0.0);
        let _ = cr.paint();
        if let Some(picture) = shown.borrow().as_ref() {
            let fit = Fit::of(size, (f64::from(area.allocated_width()), f64::from(area.allocated_height())));
            cr.translate(fit.offset.0, fit.offset.1);
            cr.scale(fit.scale, fit.scale);
            if cr.set_source_surface(picture, 0.0, 0.0).is_ok() {
                let _ = cr.paint();
            }
        }
        glib::Propagation::Stop
    });

    let at = move |area: &gtk::DrawingArea, (x, y): (f64, f64)| Fit::of(size, (f64::from(area.allocated_width()), f64::from(area.allocated_height()))).to_picture((x, y));
    let sent = input.clone();
    area.connect_button_press_event(move |area, press| {
        area.grab_focus();
        if press.event_type() == gdk::EventType::ButtonPress {
            let shift = press.state().contains(gdk::ModifierType::SHIFT_MASK);
            let _ = sent.send(Input::Press { at: at(area, press.position()), button: press.button(), shift });
        }
        glib::Propagation::Stop
    });
    let sent = input.clone();
    area.connect_button_release_event(move |area, release| {
        let _ = sent.send(Input::Released { at: at(area, release.position()), button: release.button() });
        glib::Propagation::Stop
    });
    let sent = input.clone();
    area.connect_motion_notify_event(move |area, motion| {
        let _ = sent.send(Input::Moved(at(area, motion.position())));
        glib::Propagation::Stop
    });
    let sent = input.clone();
    area.connect_scroll_event(move |_, scroll| {
        let up = match scroll.direction() {
            gdk::ScrollDirection::Up => Some(true),
            gdk::ScrollDirection::Down => Some(false),
            gdk::ScrollDirection::Smooth => Some(scroll.delta().1).filter(|dy| *dy != 0.0).map(|dy| dy < 0.0),
            _ => None,
        };
        if let Some(up) = up {
            let _ = sent.send(Input::Wheel { up });
        }
        glib::Propagation::Stop
    });
    let sent = input.clone();
    window.connect_key_press_event(move |_, key| {
        let _ = sent.send(Input::Key(*key.keyval()));
        glib::Propagation::Stop
    });
    // The engine closes the window itself once it has heard, by dropping its handle.
    window.connect_delete_event(move |_, _| {
        if OPEN.with(|all| all.borrow().contains_key(&id)) {
            let _ = input.send(Input::Closed);
            glib::Propagation::Stop
        } else {
            glib::Propagation::Proceed
        }
    });

    window.add(&area);
    match place {
        Place::Screen(screen) => {
            window.set_decorated(false);
            match gdk::Display::default().and_then(|display| monitor_at(&display, *screen).map(|i| (display, i))) {
                Some((display, i)) => window.fullscreen_on_monitor(&display.default_screen(), i),
                None => window.fullscreen(),
            }
        }
        Place::Window { title, size } => {
            window.set_title(title);
            let room = gdk::Display::default().and_then(|display| display.monitor(0)).map(|monitor| monitor.workarea());
            let (width, height) = room.map_or(*size, |room| fitted(*size, (room.width(), room.height())));
            window.set_default_size(width, height);
        }
    }
    window.show_all();
    area.grab_focus();
    Open { window, area, picture }
}

/// The monitor that lies exactly at this place among the screens.
fn monitor_at(display: &gdk::Display, screen: Rect) -> Option<i32> {
    (0..display.n_monitors()).find(|&i| {
        display.monitor(i).is_some_and(|monitor| {
            let r = monitor.geometry();
            Rect::new(r.x(), r.y(), r.width(), r.height()) == screen
        })
    })
}

/// A window size that keeps the picture's shape inside nine tenths of the room.
fn fitted((width, height): (i32, i32), (room_width, room_height): (i32, i32)) -> (i32, i32) {
    let k = (0.9 * f64::from(room_width) / f64::from(width)).min(0.9 * f64::from(room_height) / f64::from(height)).min(1.0);
    ((f64::from(width) * k).round() as i32, (f64::from(height) * k).round() as i32)
}

/// How a picture sits in a window of another size or shape: as large as it fits, centred.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Fit {
    scale: f64,
    offset: (f64, f64),
}

impl Fit {
    fn of((width, height): (i32, i32), (room_width, room_height): (f64, f64)) -> Fit {
        let scale = (room_width / f64::from(width)).min(room_height / f64::from(height));
        Fit { scale, offset: ((room_width - f64::from(width) * scale) / 2.0, (room_height - f64::from(height) * scale) / 2.0) }
    }

    fn to_picture(self, (x, y): (f64, f64)) -> (i32, i32) {
        (((x - self.offset.0) / self.scale).floor() as i32, ((y - self.offset.1) / self.scale).floor() as i32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_wider_than_its_window_is_centred_from_top_to_bottom() {
        let fit = Fit::of((2000, 1000), (1000.0, 800.0));
        assert_eq!(fit, Fit { scale: 0.5, offset: (0.0, 150.0) });
        assert_eq!(fit.to_picture((500.0, 400.0)), (1000, 500));
    }

    #[test]
    fn a_point_beside_the_picture_lies_outside_it() {
        let fit = Fit::of((100, 100), (300.0, 100.0));
        assert_eq!(fit.to_picture((50.0, 50.0)), (-50, 50));
    }

    #[test]
    fn a_window_for_a_large_picture_keeps_its_shape_inside_the_room() {
        assert_eq!(fitted((3000, 1000), (1920, 1080)), (1728, 576));
        assert_eq!(fitted((800, 600), (1920, 1080)), (800, 600));
    }
}
