//! The window that shows the own desk. The person's mouse and keyboard work there while it has
//! the focus.

use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::io;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use gtk::cairo::{Context, Filter, Format, ImageSurface};
use gtk::gdk::{EventMask, EventScroll, EventType, ScrollDirection};
use gtk::gdk_pixbuf::Pixbuf;
use gtk::glib::{self, ControlFlow, Propagation};
use gtk::prelude::*;
use knightsight_app_core::DeskEvent;
use knightsight_app_core::lang::Lang;
use knightsight_tisch::setup::Size;
use knightsight_tisch::{Desk, View};
use tauri::WebviewWindow;

use crate::platform::place::Place;

/// The time between two pictures while something moves on the desk.
const BEAT: Duration = Duration::from_millis(40);

/// The buttons an X server counts turns of the wheel as.
const UP: u8 = 4;
const DOWN: u8 = 5;
const LEFT: u8 = 6;
const RIGHT: u8 = 7;

thread_local! {
    static WINDOW: RefCell<Option<gtk::Window>> = const { RefCell::new(None) };
}

/// What the thread that fetches the pictures shares with the window.
#[derive(Default)]
struct Feed {
    frame: Mutex<Option<Vec<u8>>>,
    /// The window is gone.
    left: AtomicBool,
}

/// Brings the desk onto the screen.
pub fn show(desk: Arc<Desk>, tell: Sender<DeskEvent>, panel: WebviewWindow) {
    glib::MainContext::default().invoke(move || {
        if let Some(window) = WINDOW.with_borrow(Clone::clone) {
            window.present();
            return;
        }
        let icon = panel.gtk_window().ok().and_then(|window| window.icon());
        if let Ok(window) = open(&desk, &tell, icon) {
            WINDOW.set(Some(window));
            let _ = tell.send(DeskEvent::Shown(true));
        }
    });
}

pub fn close() {
    glib::MainContext::default().invoke(|| {
        if let Some(window) = WINDOW.with_borrow(Clone::clone) {
            window.close();
        }
    });
}

fn open(desk: &Desk, tell: &Sender<DeskEvent>, icon: Option<Pixbuf>) -> io::Result<gtk::Window> {
    let hands = Rc::new(Hands { view: desk.view()?, keys: RefCell::default(), buttons: RefCell::default(), wheel: Cell::default() });
    let size = hands.view.size();
    let feed = Arc::new(Feed::default());
    let picture = Rc::new(RefCell::new(None));
    follow(desk.view()?, Arc::clone(&feed));

    let window = gtk::Window::new(gtk::WindowType::Toplevel);
    window.set_title(Lang::spoken().desk_title());
    window.set_icon(icon.as_ref());
    window.set_default_size(size.width as i32, size.height as i32);
    let area = gtk::DrawingArea::new();
    area.set_size_request(320, 200);
    area.add_events(EventMask::POINTER_MOTION_MASK | EventMask::BUTTON_PRESS_MASK | EventMask::BUTTON_RELEASE_MASK | EventMask::SCROLL_MASK | EventMask::SMOOTH_SCROLL_MASK);
    window.add(&area);

    let shown = Rc::clone(&picture);
    area.connect_draw(move |area, cairo| {
        let _ = draw(cairo, shown.borrow().as_ref(), place(size, area));
        Propagation::Stop
    });
    work_with(&window, &area, &hands, size);

    let (watched, screen) = (Arc::clone(&feed), window.downgrade());
    glib::timeout_add_local(BEAT, move || {
        let Some(window) = screen.upgrade().filter(|_| !watched.left.load(Ordering::Relaxed)) else { return ControlFlow::Break };
        let frame = watched.frame.lock().unwrap_or_else(PoisonError::into_inner).take();
        if let Some(frame) = frame {
            picture.replace(ImageSurface::create_for_data(frame, Format::Rgb24, size.width as i32, size.height as i32, size.width as i32 * 4).ok());
            window.queue_draw();
        }
        ControlFlow::Continue
    });

    let tell = tell.clone();
    window.connect_destroy(move |_| {
        feed.left.store(true, Ordering::Relaxed);
        hands.let_go();
        WINDOW.set(None);
        let _ = tell.send(DeskEvent::Shown(false));
    });
    window.show_all();
    window.present();
    Ok(window)
}

/// Fetches the desk's pictures on a thread of its own, as each one holds up whoever asks for it.
fn follow(mut view: View, feed: Arc<Feed>) {
    thread::spawn(move || {
        while !feed.left.load(Ordering::Relaxed) && !view.is_over() {
            if let Some(frame) = view.frame(Duration::from_millis(250)) {
                *feed.frame.lock().unwrap_or_else(PoisonError::into_inner) = Some(frame);
                thread::sleep(BEAT);
            }
        }
    });
}

fn place(desk: Size, area: &gtk::DrawingArea) -> Place {
    Place::fit(desk, f64::from(area.allocated_width()), f64::from(area.allocated_height()))
}

fn draw(cairo: &Context, picture: Option<&ImageSurface>, place: Place) -> Result<(), gtk::cairo::Error> {
    cairo.set_source_rgb(0.0, 0.0, 0.0);
    cairo.paint()?;
    let Some(picture) = picture else { return Ok(()) };
    cairo.translate(place.x, place.y);
    cairo.scale(place.scale, place.scale);
    cairo.set_source_surface(picture, 0.0, 0.0)?;
    cairo.source().set_filter(Filter::Good);
    cairo.paint()
}

/// The person's mouse and keyboard on the desk.
struct Hands {
    view: View,
    keys: RefCell<BTreeSet<u8>>,
    buttons: RefCell<BTreeSet<u8>>,
    /// How far a touchpad has scrolled since the last whole turn, across and down.
    wheel: Cell<(f64, f64)>,
}

impl Hands {
    /// A held key is pressed once, as the desk's server repeats it by itself.
    fn key(&self, code: u16, down: bool) {
        let Ok(code) = u8::try_from(code) else { return };
        if held(&mut self.keys.borrow_mut(), code, down) {
            self.view.key(code, down);
        }
    }

    fn button(&self, button: u32, down: bool) {
        let Ok(button) = u8::try_from(button) else { return };
        if held(&mut self.buttons.borrow_mut(), button, down) {
            self.view.button(button, down);
        }
    }

    fn scroll(&self, event: &EventScroll) {
        let turned = match event.direction() {
            ScrollDirection::Up => vec![UP],
            ScrollDirection::Down => vec![DOWN],
            ScrollDirection::Left => vec![LEFT],
            ScrollDirection::Right => vec![RIGHT],
            _ => {
                let (turned, rest) = turns(self.wheel.get(), event.delta());
                self.wheel.set(rest);
                turned
            }
        };
        for button in turned {
            self.view.button(button, true);
            self.view.button(button, false);
        }
    }

    fn let_go(&self) {
        for code in self.keys.take() {
            self.view.key(code, false);
        }
        for button in self.buttons.take() {
            self.view.button(button, false);
        }
    }
}

/// Notes a key or button as held or let go, and tells whether that is news.
fn held(all: &mut BTreeSet<u8>, one: u8, down: bool) -> bool {
    if down { all.insert(one) } else { all.remove(&one) }
}

/// The whole turns of the wheel in what a touchpad has scrolled, and what is left for the next.
fn turns((x, y): (f64, f64), (across, down): (f64, f64)) -> (Vec<u8>, (f64, f64)) {
    let (x, y) = (x + across, y + down);
    let mut turned = vec![if y < 0.0 { UP } else { DOWN }; y.abs() as usize];
    turned.extend(vec![if x < 0.0 { LEFT } else { RIGHT }; x.abs() as usize]);
    (turned, (x.fract(), y.fract()))
}

fn work_with(window: &gtk::Window, area: &gtk::DrawingArea, hands: &Rc<Hands>, size: Size) {
    let on = Rc::clone(hands);
    area.connect_motion_notify_event(move |area, event| {
        let (x, y) = place(size, area).on_desk(size, event.position());
        on.view.point(x, y);
        Propagation::Stop
    });
    let on = Rc::clone(hands);
    area.connect_button_press_event(move |area, event| {
        // GTK reports a double click once more on top of its two presses.
        if event.event_type() == EventType::ButtonPress {
            let (x, y) = place(size, area).on_desk(size, event.position());
            on.view.point(x, y);
            on.button(event.button(), true);
        }
        Propagation::Stop
    });
    let on = Rc::clone(hands);
    area.connect_button_release_event(move |_, event| {
        on.button(event.button(), false);
        Propagation::Stop
    });
    let on = Rc::clone(hands);
    area.connect_scroll_event(move |_, event| {
        on.scroll(event);
        Propagation::Stop
    });
    let on = Rc::clone(hands);
    window.connect_key_press_event(move |_, event| {
        on.key(event.hardware_keycode(), true);
        Propagation::Stop
    });
    let on = Rc::clone(hands);
    window.connect_key_release_event(move |_, event| {
        on.key(event.hardware_keycode(), false);
        Propagation::Stop
    });
    let on = Rc::clone(hands);
    window.connect_focus_out_event(move |_, _| {
        on.let_go();
        Propagation::Proceed
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_held_key_counts_once_until_it_is_let_go() {
        let mut keys = BTreeSet::new();
        assert!(held(&mut keys, 38, true));
        assert!(!held(&mut keys, 38, true));
        assert!(held(&mut keys, 38, false));
        assert!(!held(&mut keys, 38, false));
    }

    #[test]
    fn a_touchpad_turns_the_wheel_once_it_has_scrolled_far_enough() {
        assert_eq!(turns((0.0, 0.0), (0.0, 0.5)), (vec![], (0.0, 0.5)));
        assert_eq!(turns((0.0, 0.5), (0.0, 0.75)), (vec![DOWN], (0.0, 0.25)));
        assert_eq!(turns((0.0, 0.0), (-1.0, -2.5)), (vec![UP, UP, LEFT], (0.0, -0.5)));
    }
}
