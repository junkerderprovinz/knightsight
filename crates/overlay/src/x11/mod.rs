//! The overlay on X11: one thread with a connection of its own, which takes the commands as
//! they come and ticks every 15 ms. Frame, label and arrow are windows that let clicks through;
//! the pinboard's window takes them while a tool is in hand.

pub(crate) use crate::skia as paint;
mod picker;
mod window;

use std::process::Command as Process;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use knightsight_desk::Shot;
use knightsight_desk::marking::{Marking, Part};
use knightsight_desk::x11::{self, X11Desk};
use x11rb::connection::Connection;
use x11rb::protocol::Event as XEvent;
use x11rb::protocol::xproto::{ConnectionExt as _, EventMask, InputFocus, KeyButMask};

use self::picker::Picker;
use self::window::{Layer, Screen};
use crate::colour::{Rgb, Theme};
use crate::draw::{self, Fonts};
use crate::glow::{self, BUSY_SPAN, Glow};
use crate::motion::Motion;
use crate::pointer::Pointer;
use crate::still::over;
use crate::surface::{Outcome, Press, Surface};
use crate::{Command, Event, Frame, Pick, Placed, Rect, Share, Shown, Tool};

const TICK: Duration = Duration::from_millis(15);
const RESTACK: Duration = Duration::from_millis(250);

pub use crate::elsewhere::Waker;

/// In a Wayland session the X server, where there is one, sees only some of the windows, so
/// the portals take over. Without any display the overlay shows nothing.
pub fn start(commands: Receiver<Command>, events: Sender<Event>, shown: Arc<Mutex<Shown>>) -> Waker {
    if knightsight_wayland::is_session() {
        return crate::portal::start(commands, events, shown);
    }
    let Some(screen) = Screen::open() else { return crate::elsewhere::start(commands, events, shown) };
    thread::Builder::new()
        .name("knightsight-overlay".into())
        .spawn(move || {
            let mut engine = Engine::new(screen, events, shown);
            let mut next = Instant::now();
            loop {
                match commands.recv_timeout(next.saturating_duration_since(Instant::now())) {
                    Ok(Command::Quit) | Err(RecvTimeoutError::Disconnected) => break,
                    Ok(command) => engine.command(command),
                    Err(RecvTimeoutError::Timeout) => {
                        engine.listen();
                        engine.tick();
                        next = Instant::now() + TICK;
                    }
                }
                engine.screen.flush();
            }
            engine.close();
        })
        .expect("the overlay's thread starts");
    Waker
}

/// Whether the desktop asks for dark colours, as GNOME and the desktops that follow it say.
pub(crate) fn dark_theme() -> bool {
    Process::new("gsettings").args(["get", "org.gnome.desktop.interface", "color-scheme"]).output().is_ok_and(|out| String::from_utf8_lossy(&out.stdout).contains("dark"))
}

/// The elements of the share as a reading found them, and the area they were read in.
pub(crate) type Reading = (Vec<Part>, Rect);

struct Engine {
    screen: Screen,
    events: Sender<Event>,
    shown: Arc<Mutex<Shown>>,
    clock: Instant,
    motion: Motion,
    theme: Theme,
    fonts: Option<Fonts>,
    edges: [Layer; 4],
    label: Layer,
    arrow: Layer,
    board: Layer,
    frame: Option<(Frame, X11Desk)>,
    glow: Glow,
    doing: String,
    pointer: Pointer,
    surface: Surface,
    board_dirty: bool,
    /// The share as it looked, which the pinboard is drawn on where no compositor lets the
    /// share show through it.
    backdrop: Option<(Rect, Shot)>,
    drawn_arrow: Option<((i32, i32), u8)>,
    /// The window the arrow points into, which it sits right above.
    arrow_over: Option<isize>,
    edge_colour: Option<Rgb>,
    /// Held out of the way for a picture copied off the screen or for real input.
    aside: bool,
    picker: Option<Picker>,
    restacked: Instant,
    parts: (Sender<Reading>, Receiver<Reading>),
}

impl Engine {
    fn new(screen: Screen, events: Sender<Event>, shown: Arc<Mutex<Shown>>) -> Engine {
        let passive = |screen: &Screen| screen.layer(true, EventMask::NO_EVENT);
        let input = EventMask::BUTTON_PRESS | EventMask::BUTTON_RELEASE | EventMask::POINTER_MOTION | EventMask::KEY_PRESS;
        Engine {
            edges: [(); 4].map(|_| screen.layer(false, EventMask::NO_EVENT)),
            label: passive(&screen),
            arrow: passive(&screen),
            board: screen.layer(true, input),
            screen,
            events,
            shown,
            clock: Instant::now(),
            motion: Motion::of_system(),
            theme: Theme::new(dark_theme()),
            fonts: None,
            frame: None,
            glow: Glow::default(),
            doing: String::new(),
            pointer: Pointer::default(),
            surface: Surface::default(),
            board_dirty: true,
            backdrop: None,
            drawn_arrow: None,
            arrow_over: None,
            edge_colour: None,
            aside: false,
            picker: None,
            restacked: Instant::now(),
            parts: mpsc::channel(),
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
                    self.screen.hide(&mut self.board);
                    self.backdrop = None;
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
                    self.screen.hide(layer);
                }
                self.drawn_arrow = None;
                self.screen.flush();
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

    fn close(&mut self) {
        self.close_picker(None);
        for layer in self.edges.iter().chain([&self.label, &self.arrow, &self.board]) {
            self.screen.destroy(layer.id);
        }
        self.screen.flush();
    }

    fn frame(&mut self, frame: Option<Frame>) {
        let same = self.frame.as_ref().map(|(f, _)| f.share) == frame.map(|f| f.share);
        if !same {
            self.pointer.vanish();
            self.board_dirty = true;
            self.backdrop = None;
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
                    Share::Window(handle) => X11Desk::window(handle, ()),
                    Share::Region(area) => X11Desk::region(area, "", ()),
                };
                self.frame = Some((f, desk));
            }
        }
    }

    fn hide_all(&mut self) {
        for layer in self.edges.iter_mut().chain([&mut self.label, &mut self.board, &mut self.arrow]) {
            self.screen.hide(layer);
        }
        self.drawn_arrow = None;
        self.publish();
    }

    fn pick(&mut self, kind: Pick) {
        self.close_picker(None);
        let k = self.scale();
        self.picker = Some(Picker::open(&self.screen, kind, self.theme, k));
    }

    fn close_picker(&mut self, picked: Option<crate::Picked>) {
        if let Some(picker) = self.picker.take() {
            picker.close(&self.screen);
            let _ = self.events.send(Event::Picked(picked));
        }
    }

    /// The screen's scale against 96 DPI.
    fn scale(&self) -> f32 {
        X11Desk::region(Rect::default(), "", ()).density()
    }

    fn aim(&mut self, spot: (i32, i32), clicks: u32, now: u64) {
        self.glow.busy_until = now + BUSY_SPAN;
        let Some((frame, desk)) = &self.frame else { return };
        let area = desk.area();
        let over = match frame.share {
            Share::Window(handle) => Some(handle),
            Share::Region(_) => x11::window_at(area.x + spot.0, area.y + spot.1),
        };
        if let Some(over) = over {
            self.pointer.aim(now as f64, over, spot, clicks, self.motion);
        }
    }

    fn listen(&mut self) {
        let k = self.scale();
        while let Ok(Some(event)) = self.screen.conn.poll_for_event() {
            if let Some(picker) = &mut self.picker {
                if let Some(picked) = picker.handle(&self.screen, &event, k) {
                    self.close_picker(picked);
                }
                continue;
            }
            self.board_input(&event);
        }
    }

    fn tick(&mut self) {
        let now = self.now();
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
        let k = desk.density();
        let look = self.glow.tick(now, frame.shared, k, self.motion);
        let repaint = self.edge_colour != Some(look.colour);
        self.edge_colour = Some(look.colour);
        for (edge, strip) in self.edges.iter_mut().zip(glow::edges(area, look.width)) {
            if repaint {
                self.screen.paint(edge, look.colour);
            }
            self.screen.place(edge, strip);
            self.screen.show(edge);
        }
        self.follow_board(area, k, now);
        self.follow_arrow(area, now);
        self.show_label(area, k, look.badge);
        if self.restacked.elapsed() > RESTACK {
            self.restacked = Instant::now();
            self.stack(frame);
        }
        self.publish();
    }

    fn follow_board(&mut self, area: Rect, k: f32, now: u64) {
        if self.surface.board().is_none() || self.aside {
            self.screen.hide(&mut self.board);
            return;
        }
        let density = match &self.frame {
            Some((Frame { share: Share::Window(_), .. }, desk)) => desk.density(),
            _ => 1.0,
        };
        let resized = area.width != self.surface.area.width || area.height != self.surface.area.height || density != self.surface.density || k != self.surface.k;
        let moved = area != self.surface.area;
        self.surface.place(area, density, k);
        self.read_parts(now, false);
        if resized || moved || self.board_dirty || self.surface.animating() || !self.board.shown {
            self.draw_board(now);
        }
    }

    fn draw_board(&mut self, now: u64) {
        self.board_dirty = false;
        let area = self.surface.area;
        if area.is_empty() || self.aside {
            return;
        }
        let scene = self.surface.scene(now as f64);
        let (density, theme) = (self.surface.density, self.theme);
        let Some(fonts) = self.fonts(self.surface.k) else { return };
        let Some(canvas) = draw::pinboard(&scene, area, density, fonts, theme) else { return };
        if self.screen.composited() {
            self.screen.push(&mut self.board, &canvas, (area.x, area.y), 255);
        } else {
            let Some(backdrop) = self.backdrop(area) else { return };
            self.screen.place(&mut self.board, area);
            self.screen.show(&mut self.board);
            self.screen.put(&self.board, canvas.width, canvas.height, over(&canvas.bgra(255), &backdrop), (0, 0));
        }
        self.screen.take_clicks_where_drawn(&self.board, &canvas);
    }

    // Taken before the pinboard first covers the share, and again whenever the share moves.
    fn backdrop(&mut self, area: Rect) -> Option<Shot> {
        if let Some((at, shot)) = &self.backdrop
            && *at == area
        {
            return Some(shot.clone());
        }
        self.screen.hide(&mut self.board);
        self.screen.flush();
        thread::sleep(Duration::from_millis(40));
        let shot = self.frame.as_ref()?.1.shot().ok().filter(|s| s.width as i32 == area.width && s.height as i32 == area.height)?;
        self.backdrop = Some((area, shot.clone()));
        Some(shot)
    }

    // Off this thread, since another program may take its time to answer.
    fn read_parts(&mut self, now: u64, moved: bool) {
        let Some(area) = self.surface.read_parts(now as f64, moved) else { return };
        let Some((frame, _)) = &self.frame else { return };
        let share = frame.share;
        let found = self.parts.0.clone();
        thread::spawn(move || {
            let desk = match share {
                Share::Window(handle) => X11Desk::window(handle, ()),
                Share::Region(r) => X11Desk::region(r, "", ()),
            };
            let _ = found.send((desk.parts().unwrap_or_default(), area));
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

    fn follow_arrow(&mut self, area: Rect, now: u64) {
        let Some(sprite) = self.pointer.sprite(now as f64, self.motion).filter(|_| !self.aside) else {
            self.screen.hide(&mut self.arrow);
            self.drawn_arrow = None;
            return;
        };
        let at = (area.x + sprite.spot.0.round() as i32, area.y + sprite.spot.1.round() as i32);
        let alpha = (255.0 * sprite.alpha) as u8;
        if self.drawn_arrow == Some((at, alpha)) && !sprite.moving {
            return;
        }
        let Some(canvas) = draw::arrow(&sprite, self.scale()) else { return };
        let c = canvas.width / 2;
        if !self.arrow.shown || self.arrow_over != Some(sprite.over) {
            self.restacked = self.clock;
        }
        self.arrow_over = Some(sprite.over);
        self.screen.push(&mut self.arrow, &canvas, (at.0 - c, at.1 - c), alpha);
        self.drawn_arrow = Some((at, alpha));
    }

    fn show_label(&mut self, area: Rect, k: f32, badge: Option<(f32, f32)>) {
        let Some((alpha, pulse)) = badge.filter(|_| !self.aside && !self.doing.is_empty()) else {
            self.screen.hide(&mut self.label);
            return;
        };
        let (text, theme) = (self.doing.clone(), self.theme);
        let Some(fonts) = self.fonts(k) else { return };
        let Some(canvas) = draw::label(&text, fonts, theme, pulse) else { return };
        let top = x11::screens().into_iter().find(|s| s.contains(area.x + area.width / 2, area.y + area.height / 2)).map_or(0, |s| s.y);
        let spot = glow::badge_spot(area, (canvas.width, canvas.height), top, k);
        self.screen.push(&mut self.label, &canvas, spot, (255.0 * alpha) as u8);
    }

    // Frame, label and pinboard sit right above a shared window: high enough to show, and no
    // higher, so a window the person lays over the share stays clear of them. Over a region
    // they stay on top. The arrow sits right above the window it points into.
    fn stack(&self, frame: Frame) {
        let above = match frame.share {
            Share::Window(handle) => Some(x11::top_level(handle) as u32),
            Share::Region(_) => None,
        };
        for layer in self.edges.iter().chain([&self.board, &self.label]).filter(|l| l.shown) {
            self.screen.stack_above(layer.id, above);
        }
        if self.arrow.shown
            && let Some(over) = self.arrow_over
        {
            self.screen.stack_above(self.arrow.id, Some(x11::top_level(over) as u32));
        }
    }

    fn publish(&self) {
        let placed = |layer: &Layer, takes_clicks: bool| layer.shown.then_some(Placed { area: layer.bounds, unseen_by_captures: false, takes_clicks });
        let veiled = self.surface.board().is_some_and(|b| b.tool.is_some());
        let mut windows: Vec<Placed> = self.edges.iter().filter_map(|edge| placed(edge, false)).collect();
        windows.extend(placed(&self.label, false));
        windows.extend(placed(&self.arrow, false));
        windows.extend(placed(&self.board, veiled));
        self.shown.lock().unwrap().windows = windows;
    }

    fn board_input(&mut self, event: &XEvent) {
        let now = self.now();
        let outcome = match event {
            XEvent::ButtonPress(press) if press.event == self.board.id => {
                let at = (press.root_x.into(), press.root_y.into());
                match press.detail {
                    1 => {
                        // Asked for as of the press, so the note this press opens keeps the focus it
                        // takes before this request goes out.
                        let _ = self.screen.conn.set_input_focus(InputFocus::PARENT, self.board.id, press.time);
                        self.surface.press(at, press.state.contains(KeyButMask::SHIFT))
                    }
                    4 => self.surface.wheel(true),
                    5 => self.surface.wheel(false),
                    _ => return,
                }
            }
            XEvent::MotionNotify(motion) if motion.event == self.board.id => {
                let at = (motion.root_x.into(), motion.root_y.into());
                self.screen.set_cursor(self.board.id, self.surface.cursor(at));
                let outcome = self.surface.moved(at);
                self.read_parts(now, true);
                outcome
            }
            XEvent::ButtonRelease(release) if release.event == self.board.id && release.detail == 1 => self.surface.released((release.root_x.into(), release.root_y.into())),
            XEvent::KeyPress(key) if key.event == self.board.id => match press_of(self.screen.keysym(key.detail)) {
                Some(press) => self.surface.key(press),
                None => return,
            },
            _ => return,
        };
        self.apply(outcome, now);
    }

    fn apply(&mut self, outcome: Outcome, now: u64) {
        if let Some(event) = outcome.event {
            let _ = self.events.send(event);
        }
        if outcome.beep {
            let _ = self.screen.conn.bell(0);
        }
        if outcome.redraw {
            self.draw_board(now);
        }
    }
}

/// What a key pressed on the pinboard does, by its keysym: N, P, B and S pick the tools.
pub(crate) fn press_of(keysym: u32) -> Option<Press> {
    Some(match keysym {
        0x6E => Press::Tool(Tool::Mark),
        0x70 => Press::Tool(Tool::Pin),
        0x62 => Press::Tool(Tool::Area),
        0x73 => Press::Tool(Tool::Pen),
        0xFF52 => Press::Up,
        0xFF54 => Press::Down,
        0xFF1B => Press::Escape,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use knightsight_desk::Overlay as _;
    use x11rb::CURRENT_TIME;
    use x11rb::protocol::xproto::{BUTTON_PRESS_EVENT, BUTTON_RELEASE_EVENT, CreateWindowAux, ImageFormat, MOTION_NOTIFY_EVENT, WindowClass};
    use x11rb::protocol::xtest::ConnectionExt as _;
    use x11rb::rust_connection::RustConnection;

    use super::*;
    use crate::Overlay;

    fn settle() {
        thread::sleep(Duration::from_millis(200));
    }

    fn placed(overlay: &Overlay) -> Vec<Placed> {
        overlay.inner.shown.lock().unwrap().windows.clone()
    }

    fn plain_window(x: i16, y: i16) -> (RustConnection, u32) {
        let (conn, screen) = x11rb::connect(None).expect("an X display");
        let root = conn.setup().roots[screen].root;
        let id = conn.generate_id().unwrap();
        let aux = CreateWindowAux::new().override_redirect(1).background_pixel(0xFF_FF_FF);
        conn.create_window(0, id, root, x, y, 320, 200, 0, WindowClass::INPUT_OUTPUT, 0, &aux).unwrap();
        conn.map_window(id).unwrap();
        conn.flush().unwrap();
        settle();
        (conn, id)
    }

    #[test]
    fn the_overlays_thread_answers_without_showing_anything() {
        let (overlay, _events) = Overlay::start();
        let asked = Instant::now();
        overlay.step_aside();
        assert!(asked.elapsed() < Duration::from_millis(400));
        overlay.step_back();
        overlay.doing("Taking a screenshot");
        thread::sleep(Duration::from_millis(150));
        assert!(overlay.inner.shown.lock().unwrap().windows.is_empty());
    }

    // From here on they need an X display: xvfb-run -a cargo test -p knightsight-overlay -- --ignored --test-threads=1
    #[test]
    #[ignore = "needs an X display"]
    fn the_frame_surrounds_a_window_and_follows_it() {
        let (conn, id) = plain_window(200, 200);
        let (overlay, _events) = Overlay::start();
        overlay.frame(Some(Frame { share: Share::Window(id as isize), shared: true }));
        settle();
        let around = |placed: &[Placed]| placed.iter().map(|p| p.area).reduce(|a, b| Rect::from_edges(a.x.min(b.x), a.y.min(b.y), a.right().max(b.right()), a.bottom().max(b.bottom())));
        assert_eq!(around(&placed(&overlay)), Some(Rect::new(197, 197, 326, 206)));
        conn.configure_window(id, &x11rb::protocol::xproto::ConfigureWindowAux::new().x(400).y(300)).unwrap();
        conn.flush().unwrap();
        settle();
        assert_eq!(around(&placed(&overlay)).map(|r| (r.x, r.y)), Some((397, 297)));
    }

    #[test]
    #[ignore = "needs an X display"]
    fn a_closed_window_ends_the_share() {
        let (conn, id) = plain_window(200, 200);
        let (overlay, events) = Overlay::start();
        overlay.frame(Some(Frame { share: Share::Window(id as isize), shared: true }));
        settle();
        drop(conn);
        assert_eq!(events.recv_timeout(Duration::from_secs(2)), Ok(Event::Gone));
        settle();
        assert!(placed(&overlay).is_empty());
    }

    #[test]
    #[ignore = "needs an X display"]
    fn work_shows_the_label_and_stepping_aside_hides_it_with_the_pinboard() {
        let (overlay, _events) = Overlay::start();
        let area = Rect::new(300, 300, 400, 300);
        overlay.frame(Some(Frame { share: Share::Region(area), shared: true }));
        overlay.pinboard(Some(crate::Pinboard { tool: Some(Tool::Pin), pen_width: 5.0, notes: Vec::new(), open: None, words: crate::Words::default() }));
        overlay.doing("Clicking");
        thread::sleep(Duration::from_millis(400));
        assert!(overlay.lies_over(area));
        assert_eq!(overlay.own_areas(), vec![area]);
        overlay.step_aside();
        assert!(!overlay.lies_over(area));
        overlay.step_back();
        settle();
        assert!(overlay.lies_over(area));
    }

    #[test]
    #[ignore = "needs an X display"]
    fn the_region_picker_shows_the_screen_dimmed() {
        let (conn, _id) = plain_window(200, 200);
        let (overlay, _events) = Overlay::start();
        overlay.pick(Pick::Region);
        thread::sleep(Duration::from_millis(600));
        let root = conn.setup().roots[0].root;
        let image = conn.get_image(ImageFormat::Z_PIXMAP, root, 300, 300, 1, 1, !0).unwrap().reply().unwrap();
        overlay.cancel_pick();
        assert_eq!(image.data[..3], [102, 102, 102]);
    }

    #[test]
    #[ignore = "needs an X display"]
    fn the_pinboard_lets_the_shared_window_show_through() {
        let (conn, _id) = plain_window(200, 200);
        let (overlay, _events) = Overlay::start();
        overlay.frame(Some(Frame { share: Share::Region(Rect::new(220, 220, 200, 120)), shared: true }));
        overlay.pinboard(Some(crate::Pinboard { tool: Some(Tool::Pin), pen_width: 5.0, notes: Vec::new(), open: None, words: crate::Words::default() }));
        thread::sleep(Duration::from_millis(600));
        let root = conn.setup().roots[0].root;
        let image = conn.get_image(ImageFormat::Z_PIXMAP, root, 300, 300, 1, 1, !0).unwrap().reply().unwrap();
        assert!(image.data[..3].iter().all(|&v| v > 200), "{:?}", &image.data[..3]);
    }

    #[test]
    #[ignore = "needs an X display"]
    fn a_window_focused_for_the_new_note_keeps_the_focus() {
        let (conn, card) = plain_window(700, 200);
        let (overlay, events) = Overlay::start();
        overlay.frame(Some(Frame { share: Share::Region(Rect::new(200, 200, 320, 200)), shared: true }));
        overlay.pinboard(Some(crate::Pinboard { tool: Some(Tool::Pin), pen_width: 5.0, notes: Vec::new(), open: None, words: crate::Words::default() }));
        thread::sleep(Duration::from_millis(600));
        for (kind, detail) in [(MOTION_NOTIFY_EVENT, 0), (BUTTON_PRESS_EVENT, 1), (BUTTON_RELEASE_EVENT, 1)] {
            conn.xtest_fake_input(kind, detail, CURRENT_TIME, conn.setup().roots[0].root, 300, 300, 0).unwrap();
        }
        conn.flush().unwrap();
        events.recv_timeout(Duration::from_secs(2)).unwrap();
        conn.set_input_focus(InputFocus::PARENT, card, CURRENT_TIME).unwrap();
        conn.flush().unwrap();
        settle();
        assert_eq!(conn.get_input_focus().unwrap().reply().unwrap().focus, card);
    }

    #[test]
    #[ignore = "needs an X display"]
    fn a_cancelled_picker_answers_with_nothing() {
        for kind in [Pick::Window, Pick::Region, Pick::Screen { hint: "Click to share this screen".into() }] {
            let (overlay, events) = Overlay::start();
            overlay.pick(kind);
            settle();
            overlay.cancel_pick();
            assert_eq!(events.recv_timeout(Duration::from_secs(2)), Ok(Event::Picked(None)));
        }
    }
}
