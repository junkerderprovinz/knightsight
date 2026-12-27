//! The overlay on macOS. AppKit keeps its windows on the main thread, so the engine lives there:
//! a command wakes it through the main queue, and a ticker asks it to tick every 15 ms. Frame,
//! label and arrow let clicks through; the pinboard takes them all while it is open.

pub(crate) use crate::skia as paint;
mod picker;
mod window;

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use dispatch2::DispatchQueue;
use knightsight_desk::macos::{MacDesk, has_screenshots, window_at};
use knightsight_desk::marking::{Marking, Part};
use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplication, NSBeep, NSCursor, NSEvent, NSEventModifierFlags, NSEventType};
use objc2_foundation::{NSUserDefaults, ns_string};

use self::picker::Picker;
use self::window::{FLOATING, Layer, main_height, screen_top};
use crate::colour::{Rgb, Theme};
use crate::draw::{self, Fonts};
use crate::glow::{self, BUSY_SPAN, Glow};
use crate::motion::Motion;
use crate::pointer::Pointer;
use crate::surface::{Cursor, Outcome, Press, Surface};
use crate::{Command, Event, Frame, Pick, Placed, Rect, Share, Shown, Tool};

const TICK: Duration = Duration::from_millis(15);
const RESTACK: Duration = Duration::from_millis(250);
/// The level of ordinary windows, which every shareable window has.
const NORMAL: isize = 0;
/// How far a trackpad scrolls, in points, for one step of the wheel.
const NOTCH: f64 = 12.0;

thread_local! {
    static ENGINE: RefCell<Option<Engine>> = const { RefCell::new(None) };
}

pub enum Waker {
    Main,
    Elsewhere(crate::elsewhere::Waker),
}

impl Waker {
    pub fn wake(&self) {
        match self {
            Waker::Main => DispatchQueue::main().exec_async(drain),
            Waker::Elsewhere(waker) => waker.wake(),
        }
    }
}

/// Away from the main thread, as in tests, AppKit draws nothing, so the overlay shows nothing.
pub fn start(commands: Receiver<Command>, events: Sender<Event>, shown: Arc<Mutex<Shown>>) -> Waker {
    let Some(mtm) = MainThreadMarker::new() else {
        return Waker::Elsewhere(crate::elsewhere::start(commands, events, shown));
    };
    let alive = Arc::new(AtomicBool::new(true));
    let engine = Engine::new(mtm, commands, events, shown, Arc::clone(&alive));
    ENGINE.with(|cell| *cell.borrow_mut() = Some(engine));
    tick_while(alive);
    Waker::Main
}

fn tick_while(alive: Arc<AtomicBool>) {
    let busy = Arc::new(AtomicBool::new(false));
    thread::Builder::new()
        .name("knightsight-overlay-tick".into())
        .spawn(move || {
            while alive.load(Ordering::Relaxed) {
                thread::sleep(TICK);
                // A main thread held up by something else gets one tick when it is free, not a pile.
                if !busy.swap(true, Ordering::AcqRel) {
                    let busy = Arc::clone(&busy);
                    DispatchQueue::main().exec_async(move || {
                        drain();
                        with_engine(Engine::tick);
                        busy.store(false, Ordering::Release);
                    });
                }
            }
        })
        .expect("the overlay's ticker starts");
}

/// Runs on the engine unless it is already busy further up the stack, which an event sent from
/// inside a call into AppKit could find.
fn with_engine<T: Default>(work: impl FnOnce(&mut Engine) -> T) -> T {
    ENGINE.with(|cell| cell.try_borrow_mut().ok().and_then(|mut slot| slot.as_mut().map(work)).unwrap_or_default())
}

fn drain() {
    let quit = with_engine(|engine| loop {
        match engine.commands.try_recv() {
            Ok(Command::Quit) | Err(TryRecvError::Disconnected) => break true,
            Ok(command) => engine.command(command),
            Err(TryRecvError::Empty) => break false,
        }
    });
    if quit {
        let engine = ENGINE.with(|cell| cell.borrow_mut().take());
        drop(engine);
    }
}

/// Hands an event that reached one of the overlay's windows to the engine, which says whether it
/// took it.
pub(super) fn deliver(number: isize, event: &NSEvent) -> bool {
    with_engine(|engine| engine.input(number, event))
}

/// Whether the person chose the dark appearance.
fn dark_theme() -> bool {
    NSUserDefaults::standardUserDefaults().stringForKey(ns_string!("AppleInterfaceStyle")).is_some_and(|style| style.to_string() == "Dark")
}

/// The elements of the share as a reading found them, and the area they were read in.
type Reading = (Vec<Part>, Rect);

/// A rectangle in points as pixels at `scale` pixels to the point.
fn pixels(r: Rect, scale: f32) -> Rect {
    let px = |v: i32| (v as f32 * scale).round() as i32;
    Rect::new(px(r.x), px(r.y), px(r.width), px(r.height))
}

struct Engine {
    mtm: MainThreadMarker,
    commands: Receiver<Command>,
    events: Sender<Event>,
    shown: Arc<Mutex<Shown>>,
    alive: Arc<AtomicBool>,
    clock: Instant,
    motion: Motion,
    theme: Theme,
    fonts: Option<Fonts>,
    /// Whether ScreenCaptureKit takes the pictures, which leaves the app's own windows out.
    screenshots: bool,
    edges: [Layer; 4],
    label: Layer,
    arrow: Layer,
    board: Layer,
    frame: Option<(Frame, MacDesk)>,
    /// The share's area in points and the pixels to the point of its screen, which the
    /// pinboard, the label and the arrow are drawn at.
    scaled: (Rect, f32),
    glow: Glow,
    doing: String,
    pointer: Pointer,
    surface: Surface,
    board_dirty: bool,
    drawn_arrow: Option<((i32, i32), u8)>,
    /// The window the arrow points into, which it sits right above.
    arrow_over: Option<isize>,
    edge_colour: Option<Rgb>,
    /// Held out of the way for a picture copied off the screen or for real input.
    aside: bool,
    picker: Option<Picker>,
    restacked: Instant,
    stacked: usize,
    parts: (Sender<Reading>, Receiver<Reading>),
    /// Where the pointer last was over the pinboard, in its pixels.
    tracked: Option<(i32, i32)>,
    cursor: Option<Cursor>,
    scrolled: f64,
}

impl Drop for Engine {
    fn drop(&mut self) {
        self.alive.store(false, Ordering::Relaxed);
        self.close_picker(None);
    }
}

impl Engine {
    fn new(mtm: MainThreadMarker, commands: Receiver<Command>, events: Sender<Event>, shown: Arc<Mutex<Shown>>, alive: Arc<AtomicBool>) -> Engine {
        Engine {
            mtm,
            commands,
            events,
            shown,
            alive,
            clock: Instant::now(),
            motion: Motion::of_system(),
            theme: Theme::new(dark_theme()),
            fonts: None,
            screenshots: has_screenshots(),
            edges: [(); 4].map(|_| Layer::new(false, mtm)),
            label: Layer::new(false, mtm),
            arrow: Layer::new(false, mtm),
            board: Layer::new(true, mtm),
            frame: None,
            scaled: (Rect::default(), 1.0),
            glow: Glow::default(),
            doing: String::new(),
            pointer: Pointer::default(),
            surface: Surface::default(),
            board_dirty: true,
            drawn_arrow: None,
            arrow_over: None,
            edge_colour: None,
            aside: false,
            picker: None,
            restacked: Instant::now(),
            stacked: 0,
            parts: mpsc::channel(),
            tracked: None,
            cursor: None,
            scrolled: 0.0,
        }
    }

    fn now(&self) -> u64 {
        self.clock.elapsed().as_millis() as u64
    }

    fn fonts(&mut self, k: f32) -> Option<&Fonts> {
        if self.fonts.as_ref().is_none_or(|f| f.k != k) {
            self.fonts = Fonts::new(k);
        }
        self.fonts.as_ref()
    }

    /// The pointer in points from the top left corner of the main screen.
    fn mouse(&self) -> (f64, f64) {
        let at = NSEvent::mouseLocation();
        (at.x, main_height(self.mtm) - at.y)
    }

    fn command(&mut self, command: Command) {
        let now = self.now();
        match command {
            Command::Frame(frame) => self.frame(frame),
            Command::Doing(label) => {
                self.doing = label;
                self.glow.request = Some(now);
            }
            Command::Pick(kind) => self.pick(kind),
            Command::CancelPick => self.close_picker(None),
            Command::Pinboard(board) => {
                let open = board.is_some();
                self.surface.show(board.map(|b| *b));
                self.board_dirty = true;
                if !open {
                    self.board.hide();
                    self.tracked = None;
                }
            }
            Command::Flash(note) => {
                self.surface.flash(note, now as f64);
                self.board_dirty = true;
            }
            Command::Aim { spot, clicks } => self.aim(spot, clicks, now),
            Command::Keep => {
                self.pointer.keep(now as f64, self.motion);
                self.glow.busy_until = now + BUSY_SPAN;
            }
            Command::StepAside(done) => {
                self.aside = true;
                for layer in [&mut self.label, &mut self.board, &mut self.arrow] {
                    layer.hide();
                }
                self.drawn_arrow = None;
                self.publish();
                let _ = done.send(());
            }
            Command::StepBack => {
                self.aside = false;
                self.board_dirty = true;
            }
            Command::Quit => {}
        }
    }

    fn frame(&mut self, frame: Option<Frame>) {
        let same = self.frame.as_ref().map(|(f, _)| f.share) == frame.map(|f| f.share);
        if !same {
            self.pointer.vanish();
            self.board_dirty = true;
        }
        match frame {
            None => {
                self.frame = None;
                self.hide_all();
            }
            Some(f) if same => {
                if let Some((current, _)) = &mut self.frame {
                    *current = f;
                }
            }
            Some(f) => {
                let desk = match f.share {
                    Share::Window(handle) => MacDesk::window(handle, ()),
                    Share::Region(area) => MacDesk::region(area, "", ()),
                };
                self.frame = Some((f, desk));
            }
        }
    }

    fn hide_all(&mut self) {
        for layer in self.edges.iter_mut().chain([&mut self.label, &mut self.board, &mut self.arrow]) {
            layer.hide();
        }
        self.drawn_arrow = None;
        self.publish();
    }

    fn pick(&mut self, kind: Pick) {
        self.close_picker(None);
        // The sheets need the keyboard for Escape, which only the app in front gets.
        #[allow(deprecated)]
        NSApplication::sharedApplication(self.mtm).activateIgnoringOtherApps(true);
        let (x, y) = self.mouse();
        self.picker = Some(Picker::open(kind, self.theme, (x as i32, y as i32), self.mtm));
    }

    fn close_picker(&mut self, picked: Option<crate::Picked>) {
        if self.picker.take().is_some() {
            self.set_cursor(None);
            let _ = self.events.send(Event::Picked(picked));
        }
    }

    fn aim(&mut self, spot: (i32, i32), clicks: u32, now: u64) {
        self.glow.busy_until = now + BUSY_SPAN;
        let Some((frame, desk)) = &self.frame else { return };
        let area = desk.area();
        let over = match frame.share {
            Share::Window(handle) => Some(handle),
            Share::Region(_) => window_at(area.x + spot.0, area.y + spot.1),
        };
        if let Some(over) = over {
            self.pointer.aim(now as f64, over, spot, clicks, self.motion);
        }
    }

    fn tick(&mut self) {
        let now = self.now();
        let (x, y) = self.mouse();
        if let Some(picker) = &mut self.picker {
            picker.hover((x as i32, y as i32));
            let cursor = if picker.crosshair() { Cursor::Cross } else { Cursor::Hand };
            self.set_cursor(Some(cursor));
        }
        self.took_parts(now);
        let Some((frame, desk)) = &self.frame else { return };
        let frame = *frame;
        if desk.is_gone() {
            self.frame = None;
            self.hide_all();
            let _ = self.events.send(Event::Gone);
            return;
        }
        let area = desk.area();
        if desk.is_hidden() || area.is_empty() {
            self.pointer.vanish();
            self.hide_all();
            return;
        }
        if area != self.scaled.0 {
            self.scaled = (area, desk.density());
        }
        let scale = self.scaled.1;
        let look = self.glow.tick(now, frame.shared, 1.0, self.motion);
        let repaint = self.edge_colour != Some(look.colour);
        self.edge_colour = Some(look.colour);
        for (edge, strip) in self.edges.iter_mut().zip(glow::edges(area, look.width)) {
            if repaint {
                edge.paint(look.colour, 0.9);
            }
            edge.place(strip);
            edge.show();
        }
        self.follow_board(area, scale, now, (x, y));
        self.follow_arrow(area, scale, now);
        self.show_label(area, scale, look.badge);
        let stacked = self.edges.iter().chain([&self.label, &self.arrow, &self.board]).filter(|l| l.shown).count();
        // A window that just showed came up in front of everything, so it goes back down at once.
        if self.restacked.elapsed() > RESTACK || stacked != self.stacked {
            self.restacked = Instant::now();
            self.stacked = stacked;
            self.stack(frame);
        }
        self.publish();
    }

    fn follow_board(&mut self, area: Rect, scale: f32, now: u64, mouse: (f64, f64)) {
        if self.surface.board().is_none() || self.aside {
            self.board.hide();
            return;
        }
        let at = pixels(area, scale);
        let resized = at.width != self.surface.area.width || at.height != self.surface.area.height || scale != self.surface.density;
        let moved = at != self.surface.area;
        self.surface.place(at, scale, scale);
        self.read_parts(now, false);
        if resized || moved || self.board_dirty || self.surface.animating() || !self.board.shown {
            self.draw_board(now);
        }
        let point = (mouse.0.round() as i32, mouse.1.round() as i32);
        if self.board.shown && self.board.bounds.contains(point.0, point.1) {
            let at = ((mouse.0 * f64::from(scale)).round() as i32, (mouse.1 * f64::from(scale)).round() as i32);
            self.track(at, now);
            self.set_cursor(Some(self.surface.cursor(at)));
        } else if self.tracked.take().is_some() {
            self.set_cursor(None);
        }
    }

    /// Follows the pointer over the pinboard, which is how it learns of moves and drags alike.
    fn track(&mut self, at: (i32, i32), now: u64) {
        if self.tracked == Some(at) {
            return;
        }
        self.tracked = Some(at);
        let outcome = self.surface.moved(at);
        self.read_parts(now, true);
        self.apply(outcome, now);
    }

    fn set_cursor(&mut self, cursor: Option<Cursor>) {
        if self.cursor == cursor {
            return;
        }
        self.cursor = cursor;
        let shape = match cursor {
            Some(Cursor::Cross) => NSCursor::crosshairCursor(),
            Some(Cursor::Hand) => NSCursor::pointingHandCursor(),
            Some(Cursor::Arrow) | None => NSCursor::arrowCursor(),
        };
        shape.set();
    }

    fn draw_board(&mut self, now: u64) {
        self.board_dirty = false;
        let area = self.surface.area;
        if area.is_empty() || self.aside {
            return;
        }
        let scene = self.surface.scene(now as f64);
        let (density, theme, origin) = (self.surface.density, self.theme, (self.scaled.0.x, self.scaled.0.y));
        let Some(fonts) = self.fonts(self.surface.k) else { return };
        let Some(canvas) = draw::pinboard(&scene, area, density, fonts, theme) else { return };
        self.board.push(&canvas, origin, density, 1.0);
    }

    // Off this thread, since another program may take its time to answer.
    fn read_parts(&mut self, now: u64, moved: bool) {
        let Some(at) = self.surface.read_parts(now as f64, moved) else { return };
        let Some((frame, _)) = &self.frame else { return };
        let (share, scale) = (frame.share, self.scaled.1);
        let found = self.parts.0.clone();
        thread::spawn(move || {
            let desk = match share {
                Share::Window(handle) => MacDesk::window(handle, ()),
                Share::Region(r) => MacDesk::region(r, "", ()),
            };
            let parts = desk.parts().unwrap_or_default().into_iter().map(|p| Part { bounds: pixels(p.bounds, scale), ..p }).collect();
            let _ = found.send((parts, at));
        });
    }

    fn took_parts(&mut self, now: u64) {
        while let Ok((parts, at)) = self.parts.1.try_recv() {
            if self.surface.took_parts(parts, at, now as f64) {
                self.board_dirty = true;
            } else {
                self.read_parts(now, false);
            }
        }
    }

    fn follow_arrow(&mut self, area: Rect, scale: f32, now: u64) {
        let Some(sprite) = self.pointer.sprite(now as f64, self.motion).filter(|_| !self.aside) else {
            self.arrow.hide();
            self.drawn_arrow = None;
            return;
        };
        let at = (area.x + sprite.spot.0.round() as i32, area.y + sprite.spot.1.round() as i32);
        let alpha = (255.0 * sprite.alpha) as u8;
        if self.drawn_arrow == Some((at, alpha)) && !sprite.moving {
            return;
        }
        let Some(canvas) = draw::arrow(&sprite, scale) else { return };
        let c = (canvas.width as f32 / 2.0 / scale).round() as i32;
        if self.arrow_over != Some(sprite.over) {
            self.restacked = self.clock;
        }
        self.arrow_over = Some(sprite.over);
        self.arrow.push(&canvas, (at.0 - c, at.1 - c), scale, sprite.alpha);
        self.drawn_arrow = Some((at, alpha));
    }

    fn show_label(&mut self, area: Rect, scale: f32, badge: Option<(f32, f32)>) {
        let Some((alpha, pulse)) = badge.filter(|_| !self.aside && !self.doing.is_empty()) else {
            self.label.hide();
            return;
        };
        let (text, theme, mtm) = (self.doing.clone(), self.theme, self.mtm);
        let Some(fonts) = self.fonts(scale) else { return };
        let Some(canvas) = draw::label(&text, fonts, theme, pulse) else { return };
        let size = ((canvas.width as f32 / scale).ceil() as i32, (canvas.height as f32 / scale).ceil() as i32);
        let top = screen_top(area.x + area.width / 2, area.y + area.height / 2, mtm);
        let spot = glow::badge_spot(area, size, top, 1.0);
        self.label.push(&canvas, spot, scale, alpha);
    }

    // Frame, label and pinboard sit right above a shared window: high enough to show, and no
    // higher, so a window the person lays over the share stays clear of them. Over a region
    // they float on top. The arrow sits right above the window it points into.
    fn stack(&self, frame: Frame) {
        // Each goes right above the window, below the ones placed before it.
        let marks = [&self.label, &self.board].into_iter().chain(&self.edges).filter(|l| l.shown);
        match frame.share {
            Share::Window(handle) => marks.for_each(|layer| {
                layer.level(NORMAL);
                layer.above(handle);
            }),
            Share::Region(_) => marks.for_each(|layer| {
                layer.level(FLOATING);
                layer.window.orderFrontRegardless();
            }),
        }
        if self.arrow.shown
            && let Some(over) = self.arrow_over
        {
            self.arrow.level(NORMAL);
            self.arrow.above(over);
        }
    }

    fn publish(&self) {
        let unseen = self.screenshots || self.frame.as_ref().is_some_and(|(f, _)| matches!(f.share, Share::Window(_)));
        let placed = |layer: &Layer, takes_clicks: bool| layer.shown.then_some(Placed { area: layer.bounds, unseen_by_captures: unseen, takes_clicks });
        let mut windows: Vec<Placed> = self.edges.iter().filter_map(|edge| placed(edge, false)).collect();
        windows.extend(placed(&self.label, false));
        windows.extend(placed(&self.arrow, false));
        windows.extend(placed(&self.board, true));
        self.shown.lock().unwrap().windows = windows;
    }

    fn input(&mut self, number: isize, event: &NSEvent) -> bool {
        let kind = event.r#type();
        let (x, y) = self.mouse();
        if let Some(picker) = &mut self.picker {
            if !picker.owns(number) {
                return false;
            }
            let at = (x as i32, y as i32);
            let picked = match kind {
                NSEventType::RightMouseDown => Some(None),
                NSEventType::KeyDown if event.keyCode() == ESCAPE => Some(None),
                NSEventType::LeftMouseDown => {
                    picker.press(at);
                    None
                }
                NSEventType::LeftMouseDragged => {
                    picker.hover(at);
                    None
                }
                NSEventType::LeftMouseUp => picker.release(at),
                NSEventType::KeyDown => None,
                _ => return false,
            };
            if let Some(picked) = picked {
                self.close_picker(picked);
            }
            return true;
        }
        if number != self.board.number() || !self.board.shown {
            return false;
        }
        let now = self.now();
        let scale = f64::from(self.scaled.1);
        let at = ((x * scale).round() as i32, (y * scale).round() as i32);
        let outcome = match kind {
            NSEventType::LeftMouseDown => {
                self.track(at, now);
                self.board.make_key();
                self.surface.press(at, event.modifierFlags().contains(NSEventModifierFlags::Shift))
            }
            NSEventType::LeftMouseDragged => {
                self.track(at, now);
                return true;
            }
            NSEventType::LeftMouseUp => {
                self.track(at, now);
                self.surface.released(at)
            }
            NSEventType::ScrollWheel => {
                let dy = event.scrollingDeltaY();
                let up = if event.hasPreciseScrollingDeltas() {
                    self.scrolled += dy;
                    if self.scrolled.abs() < NOTCH {
                        return true;
                    }
                    let up = self.scrolled > 0.0;
                    self.scrolled = 0.0;
                    up
                } else if dy != 0.0 {
                    dy > 0.0
                } else {
                    return true;
                };
                self.surface.wheel(up)
            }
            NSEventType::KeyDown => {
                let typed = event.charactersIgnoringModifiers().map(|c| c.to_string()).unwrap_or_default();
                match press_of(event.keyCode(), &typed) {
                    Some(press) => self.surface.key(press),
                    None => return true,
                }
            }
            _ => return false,
        };
        self.apply(outcome, now);
        true
    }

    fn apply(&mut self, outcome: Outcome, now: u64) {
        if let Some(event) = outcome.event {
            let _ = self.events.send(event);
        }
        if outcome.beep {
            NSBeep();
        }
        if outcome.redraw {
            self.draw_board(now);
        }
    }
}

const ESCAPE: u16 = 0x35;
const UP: u16 = 0x7E;
const DOWN: u16 = 0x7D;

/// What a key pressed on the pinboard does: N, P, B and S pick the tools in any layout, and the
/// arrows and Escape go by their place on the keyboard.
fn press_of(code: u16, typed: &str) -> Option<Press> {
    Some(match (code, typed) {
        (UP, _) => Press::Up,
        (DOWN, _) => Press::Down,
        (ESCAPE, _) => Press::Escape,
        (_, "n") => Press::Tool(Tool::Mark),
        (_, "p") => Press::Tool(Tool::Pin),
        (_, "b") => Press::Tool(Tool::Area),
        (_, "s") => Press::Tool(Tool::Pen),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Overlay;

    #[test]
    fn the_letters_pick_the_tools_and_the_arrows_go_by_their_keys() {
        assert_eq!(press_of(0x2D, "n"), Some(Press::Tool(Tool::Mark)));
        assert_eq!(press_of(0x01, "s"), Some(Press::Tool(Tool::Pen)));
        assert_eq!(press_of(UP, "\u{f700}"), Some(Press::Up));
        assert_eq!(press_of(ESCAPE, "\u{1b}"), Some(Press::Escape));
        assert_eq!(press_of(0x00, "a"), None);
    }

    #[test]
    fn a_rectangle_in_points_doubles_on_a_retina_screen() {
        assert_eq!(pixels(Rect::new(-10, 20, 300, 200), 2.0), Rect::new(-20, 40, 600, 400));
    }

    #[test]
    fn away_from_the_main_thread_the_overlay_shows_nothing_and_still_answers() {
        let (overlay, events) = Overlay::start();
        overlay.pick(Pick::Window);
        assert_eq!(events.recv_timeout(Duration::from_secs(2)), Ok(Event::Picked(None)));
        assert!(overlay.inner.shown.lock().unwrap().windows.is_empty());
    }
}
