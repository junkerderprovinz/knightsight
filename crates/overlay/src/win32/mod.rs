//! The overlay on Windows: one thread with a message loop, a message-only window that takes the
//! commands and ticks every 15 ms, and layered windows for everything that shows. The thread
//! counts in physical pixels on every screen, whatever the process does.

pub(crate) mod paint;
mod picker;
mod window;

use std::cell::RefCell;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Instant;

use knightsight_desk::marking::{Marking, Part};
use knightsight_desk::win32::WindowsDesk;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Diagnostics::Debug::MessageBeep;
use windows::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetThreadDpiAwarenessContext};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, ReleaseCapture, SetCapture, VK_B, VK_DOWN, VK_ESCAPE, VK_N, VK_P, VK_S, VK_SHIFT, VK_UP};
use windows::Win32::UI::WindowsAndMessaging::*;

use self::paint::Canvas;
use self::picker::Picker;
use crate::colour::Theme;
use crate::draw::{self, Fonts};
use crate::glow::{self, BUSY_SPAN, Glow};
use crate::motion::Motion;
use crate::pointer::Pointer;
use crate::surface::{Cursor, Outcome, Press, Surface};
use crate::{Command, Event, Frame, Pick, Picked, Placed, Rect, Share, Shown, Tool};

const WAKE: u32 = WM_APP;
const PARTS: u32 = WM_APP + 1;
const TICK: usize = 1;

/// The elements of the share as a reading found them, and the area they were read in.
type Reading = (Vec<Part>, Rect);

/// Wakes the overlay's thread for the commands waiting on its channel.
pub struct Waker(isize);

impl Waker {
    pub fn wake(&self) {
        let _ = unsafe { PostMessageW(Some(HWND(self.0 as _)), WAKE, WPARAM(0), LPARAM(0)) };
    }
}

pub fn start(commands: Receiver<Command>, events: Sender<Event>, shown: Arc<Mutex<Shown>>) -> Waker {
    let (handed, controller) = mpsc::channel();
    thread::Builder::new()
        .name("knightsight-overlay".into())
        .spawn(move || {
            unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
            window::register(Some(procedure));
            let instance = unsafe { windows::Win32::System::LibraryLoader::GetModuleHandleW(None) }.unwrap_or_default();
            let controller = unsafe { CreateWindowExW(WINDOW_EX_STYLE(0), window::OVERLAY, None, WINDOW_STYLE(0), 0, 0, 0, 0, Some(HWND_MESSAGE), None, Some(instance.into()), None) }.unwrap_or_default();
            let _ = handed.send(controller.0 as isize);
            let engine = Engine::new(controller, commands, events, shown);
            ENGINE.with(|e| *e.borrow_mut() = Some(engine));
            unsafe { SetTimer(Some(controller), TICK, 15, None) };
            let mut message = MSG::default();
            while unsafe { GetMessageW(&mut message, None, 0, 0) }.as_bool() {
                unsafe {
                    let _ = TranslateMessage(&message);
                    DispatchMessageW(&message);
                }
            }
            ENGINE.with(|e| e.borrow_mut().take());
        })
        .expect("the overlay's thread starts");
    Waker(controller.recv().unwrap_or_default())
}

thread_local! {
    static ENGINE: RefCell<Option<Engine>> = const { RefCell::new(None) };
}

// Moving and showing windows sends messages back into this procedure before the call returns.
// Those find the engine busy and get the default answer.
unsafe extern "system" fn procedure(h: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // A window moved onto a screen of another density keeps the size the overlay gave it.
    if message == WM_DPICHANGED {
        return LRESULT(0);
    }
    let handled = ENGINE.with(|e| e.try_borrow_mut().ok().and_then(|mut e| e.as_mut().and_then(|e| e.handle(h, message, w))));
    handled.unwrap_or_else(|| unsafe { DefWindowProcW(h, message, w, l) })
}

struct Engine {
    controller: HWND,
    commands: Receiver<Command>,
    events: Sender<Event>,
    shown: Arc<Mutex<Shown>>,
    parts: (Sender<Reading>, Receiver<Reading>),
    clock: Instant,
    motion: Motion,
    theme: Theme,
    fonts: Option<Fonts>,
    edges: [HWND; 4],
    label: HWND,
    arrow: HWND,
    arrow_unseen: bool,
    board: HWND,
    frame: Option<(Frame, WindowsDesk)>,
    glow: Glow,
    doing: String,
    pointer: Pointer,
    surface: Surface,
    /// The pinboard's last picture, pushed again where the share moves without changing size.
    drawn_board: Option<Canvas>,
    board_dirty: bool,
    drawn_arrow: Option<((i32, i32), u8)>,
    /// Held out of the way for a picture copied off the screen or for real input.
    aside: bool,
    picker: Option<Picker>,
}

impl Engine {
    fn new(controller: HWND, commands: Receiver<Command>, events: Sender<Event>, shown: Arc<Mutex<Shown>>) -> Engine {
        let arrow = window::passive(true);
        // The arrow stays out of every picture of the screen, so the assistant never sees its own pointer.
        let arrow_unseen = unsafe { SetWindowDisplayAffinity(arrow, WDA_EXCLUDEFROMCAPTURE) }.is_ok();
        Engine {
            controller,
            commands,
            events,
            shown,
            parts: mpsc::channel(),
            clock: Instant::now(),
            motion: Motion::of_system(),
            theme: Theme::new(window::dark_theme()),
            fonts: None,
            edges: [(); 4].map(|_| window::edge()),
            label: window::passive(true),
            arrow,
            arrow_unseen,
            board: window::create(window::OVERLAY, WS_EX_LAYERED),
            frame: None,
            glow: Glow::default(),
            doing: String::new(),
            pointer: Pointer::default(),
            surface: Surface::default(),
            drawn_board: None,
            board_dirty: true,
            drawn_arrow: None,
            aside: false,
            picker: None,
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

    fn handle(&mut self, h: HWND, message: u32, w: WPARAM) -> Option<LRESULT> {
        if h == self.controller {
            match message {
                WAKE => self.drain(),
                WM_TIMER => self.tick(),
                PARTS => self.took_parts(),
                _ => return None,
            }
            return Some(LRESULT(0));
        }
        if let Some(picker) = self.picker.as_mut().filter(|p| p.owns(h)) {
            let (answer, done) = picker.handle(h, message, w);
            if let Some(picked) = done {
                self.close_picker(picked);
            }
            return answer;
        }
        if h == self.board {
            return self.board_input(message, w);
        }
        None
    }

    fn drain(&mut self) {
        while let Ok(command) = self.commands.try_recv() {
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
                        window::hide(self.board);
                        self.drawn_board = None;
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
                    window::hide(self.label);
                    window::hide(self.board);
                    self.publish();
                    let _ = done.send(());
                }
                Command::StepBack => {
                    self.aside = false;
                    self.board_dirty = true;
                }
                Command::Quit => {
                    self.close_picker(None);
                    for h in self.edges.into_iter().chain([self.label, self.arrow, self.board, self.controller]) {
                        let _ = unsafe { DestroyWindow(h) };
                    }
                    unsafe { PostQuitMessage(0) };
                    return;
                }
            }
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
                    Share::Window(handle) => WindowsDesk::window(handle, ()),
                    Share::Region(area) => WindowsDesk::region(area, "", ()),
                };
                self.frame = Some((f, desk));
            }
        }
    }

    fn hide_all(&mut self) {
        for h in self.edges.into_iter().chain([self.label, self.board]) {
            window::hide(h);
        }
        self.hide_arrow();
        self.publish();
    }

    fn hide_arrow(&mut self) {
        if window::is_visible(self.arrow) {
            // Blank first, so the next showing starts from nothing instead of this picture.
            if let Some(mut blank) = Canvas::new(1, 1) {
                blank.push(self.arrow, (0, 0), 0);
            }
            window::hide(self.arrow);
        }
        self.drawn_arrow = None;
    }

    fn pick(&mut self, kind: Pick) {
        self.close_picker(None);
        self.picker = Some(Picker::open(kind, self.theme));
    }

    fn close_picker(&mut self, picked: Option<Picked>) {
        if let Some(picker) = self.picker.take() {
            picker.close();
            let _ = self.events.send(Event::Picked(picked));
        }
    }

    fn aim(&mut self, spot: (i32, i32), clicks: u32, now: u64) {
        self.glow.busy_until = now + BUSY_SPAN;
        let Some((_, desk)) = &self.frame else { return };
        let area = desk.area();
        let over = match desk_window(&self.frame) {
            Some(h) => Some(h),
            None => window::root_at(area.x + spot.0, area.y + spot.1),
        };
        if let Some(over) = over {
            self.pointer.aim(now as f64, over.0 as isize, spot, clicks, self.motion);
        }
    }

    fn tick(&mut self) {
        let now = self.now();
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
        let k = window::scale_of(area);
        let look = self.glow.tick(now, frame.shared, k, self.motion);
        for (&h, strip) in self.edges.iter().zip(glow::edges(area, look.width)) {
            window::paint_edge(h, look.colour.bgr());
            window::place(h, strip);
        }
        self.follow_board(area, k, now);
        self.follow_arrow(area, now);
        self.show_label(area, k, look.badge);
        self.stack(frame);
        self.publish();
    }

    fn follow_board(&mut self, area: Rect, k: f32, now: u64) {
        if self.surface.board().is_none() || self.aside {
            window::hide(self.board);
            return;
        }
        let density = desk_window(&self.frame).map_or(1.0, window::density);
        let resized = area.width != self.surface.area.width || area.height != self.surface.area.height || density != self.surface.density || k != self.surface.k;
        let moved = area != self.surface.area;
        self.surface.place(area, density, k);
        self.read_parts(now, false);
        if resized || self.board_dirty || self.surface.animating() || self.drawn_board.is_none() {
            self.draw_board(now);
        } else if moved || !window::is_visible(self.board) {
            if let Some(canvas) = &mut self.drawn_board {
                canvas.push(self.board, (area.x, area.y), 255);
            }
            window::show(self.board);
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
        let Some(mut canvas) = draw::pinboard(&scene, area, density, fonts, theme) else { return };
        canvas.push(self.board, (area.x, area.y), 255);
        window::show(self.board);
        self.drawn_board = Some(canvas);
    }

    // Off this thread, since another program may take its time to answer.
    fn read_parts(&mut self, now: u64, moved: bool) {
        let Some(area) = self.surface.read_parts(now as f64, moved) else { return };
        let Some((frame, _)) = &self.frame else { return };
        let share = frame.share;
        let (found, controller) = (self.parts.0.clone(), self.controller.0 as isize);
        thread::spawn(move || {
            let desk = match share {
                Share::Window(handle) => WindowsDesk::window(handle, ()),
                Share::Region(r) => WindowsDesk::region(r, "", ()),
            };
            let _ = found.send((desk.parts().unwrap_or_default(), area));
            let _ = unsafe { PostMessageW(Some(HWND(controller as _)), PARTS, WPARAM(0), LPARAM(0)) };
        });
    }

    fn took_parts(&mut self) {
        while let Ok((parts, at)) = self.parts.1.try_recv() {
            let now = self.now();
            if self.surface.took_parts(parts, at, now as f64) {
                self.draw_board(now);
            } else {
                self.read_parts(now, false);
            }
        }
    }

    fn follow_arrow(&mut self, area: Rect, now: u64) {
        let Some(sprite) = self.pointer.sprite(now as f64, self.motion) else {
            self.hide_arrow();
            return;
        };
        let over = HWND(sprite.over as _);
        if !window::exists(over) {
            self.pointer.vanish();
            self.hide_arrow();
            return;
        }
        let at = (area.x + sprite.spot.0.round() as i32, area.y + sprite.spot.1.round() as i32);
        let alpha = (255.0 * sprite.alpha) as u8;
        self.stack_arrow(over);
        if self.drawn_arrow == Some((at, alpha)) && !sprite.moving {
            return;
        }
        let k = window::scale_at(at.0, at.1);
        let Some(mut canvas) = draw::arrow(&sprite, k) else { return };
        let c = canvas.width / 2;
        canvas.push(self.arrow, (at.0 - c, at.1 - c), alpha);
        window::show(self.arrow);
        self.drawn_arrow = Some((at, alpha));
    }

    fn show_label(&mut self, area: Rect, k: f32, badge: Option<(f32, f32)>) {
        let Some((alpha, pulse)) = badge.filter(|_| !self.aside && !self.doing.is_empty()) else {
            window::hide(self.label);
            return;
        };
        let (text, theme) = (self.doing.clone(), self.theme);
        let Some(fonts) = self.fonts(k) else { return };
        let Some(mut canvas) = draw::label(&text, fonts, theme, pulse) else { return };
        let spot = glow::badge_spot(area, (canvas.width, canvas.height), window::screen_of(area).y, k);
        canvas.push(self.label, spot, (255.0 * alpha) as u8);
        window::show(self.label);
    }

    fn marks(&self) -> Vec<HWND> {
        self.edges.into_iter().chain([self.label, self.board]).filter(|&h| window::is_visible(h)).collect()
    }

    // Frame, label and pinboard sit right above a shared window: high enough to show, and no
    // higher, so a window the person has laid over the share stays clear of them.
    fn stack(&self, frame: Frame) {
        let marks = self.marks();
        let share = desk_window(&self.frame);
        let top = share.is_none_or(window::is_topmost);
        for h in self.edges.into_iter().chain([self.label, self.board]) {
            window::set_topmost(h, top);
        }
        let Some(share) = share.filter(|_| !top) else { return };
        if frame.shared
            && let Some((_, desk)) = &self.frame
        {
            desk.sink_popups();
        }
        let (settled, next) = settled(share, &marks);
        if settled {
            return;
        }
        for &h in &marks {
            match next.filter(|&n| !window::is_topmost(n)) {
                Some(next) => window::put_under(h, next),
                None => window::lift(h),
            }
        }
    }

    // Right above the window it points into, the menus that window owns and the marks of the
    // share, and no higher, so whatever covers that window covers the arrow too.
    fn stack_arrow(&self, target: HWND) {
        let marks = self.marks();
        window::set_topmost(self.arrow, window::is_topmost(target) || desk_window(&self.frame).is_none());
        let mut settled = false;
        let mut w = window::above(target);
        while let Some(next) = w.filter(|&n| n == self.arrow || marks.contains(&n) || window::is_owned_by(n, target)) {
            settled = next == self.arrow;
            w = window::above(next);
        }
        if settled {
            return;
        }
        match w.filter(|&n| !window::is_topmost(n)) {
            Some(next) => window::put_under(self.arrow, next),
            None => window::lift(self.arrow),
        }
    }

    fn publish(&self) {
        let placed = |h: HWND, unseen_by_captures: bool, takes_clicks: bool| {
            window::is_visible(h).then(|| Placed { area: window::bounds(h), unseen_by_captures, takes_clicks })
        };
        let veiled = self.surface.board().is_some_and(|b| b.tool.is_some());
        let mut windows: Vec<Placed> = self.edges.iter().filter_map(|&h| placed(h, false, false)).collect();
        windows.extend(placed(self.label, false, false));
        windows.extend(placed(self.arrow, self.arrow_unseen, false));
        windows.extend(placed(self.board, false, veiled));
        self.shown.lock().unwrap().windows = windows;
    }

    fn board_input(&mut self, message: u32, w: WPARAM) -> Option<LRESULT> {
        let at = window::cursor();
        let now = self.now();
        let outcome = match message {
            WM_LBUTTONDOWN => {
                unsafe { SetCapture(self.board) };
                let shift = unsafe { GetKeyState(i32::from(VK_SHIFT.0)) } < 0;
                self.surface.press(at, shift)
            }
            WM_MOUSEMOVE => {
                let outcome = self.surface.moved(at);
                self.read_parts(now, true);
                outcome
            }
            WM_LBUTTONUP => {
                let _ = unsafe { ReleaseCapture() };
                self.surface.released(at)
            }
            WM_MOUSEWHEEL => self.surface.wheel((w.0 >> 16) as i16 > 0),
            WM_KEYDOWN => {
                let press = match w.0 as u16 {
                    k if k == VK_N.0 => Press::Tool(Tool::Mark),
                    k if k == VK_P.0 => Press::Tool(Tool::Pin),
                    k if k == VK_B.0 => Press::Tool(Tool::Area),
                    k if k == VK_S.0 => Press::Tool(Tool::Pen),
                    k if k == VK_UP.0 => Press::Up,
                    k if k == VK_DOWN.0 => Press::Down,
                    k if k == VK_ESCAPE.0 => Press::Escape,
                    _ => return None,
                };
                let outcome = self.surface.key(press);
                if outcome.ignored {
                    return None;
                }
                outcome
            }
            WM_SETCURSOR => {
                window::set_cursor(match self.surface.cursor(at) {
                    Cursor::Arrow => IDC_ARROW,
                    Cursor::Cross => IDC_CROSS,
                    Cursor::Hand => IDC_HAND,
                });
                return Some(LRESULT(1));
            }
            _ => return None,
        };
        self.apply(outcome, now);
        Some(LRESULT(0))
    }

    fn apply(&mut self, outcome: Outcome, now: u64) {
        if let Some(event) = outcome.event {
            let _ = self.events.send(event);
        }
        if outcome.beep {
            let _ = unsafe { MessageBeep(MB_OK) };
        }
        if outcome.redraw {
            self.draw_board(now);
        }
    }
}

fn desk_window(frame: &Option<(Frame, WindowsDesk)>) -> Option<HWND> {
    match frame.as_ref()?.0.share {
        Share::Window(handle) => Some(HWND(handle as _)),
        Share::Region(_) => None,
    }
}

/// Whether every mark lies above the share with no other program's window between, and the
/// first such window above the share, which the marks belong under.
fn settled(share: HWND, marks: &[HWND]) -> (bool, Option<HWND>) {
    let mut seen = 0;
    let mut next = window::above(share);
    while let Some(w) = next.filter(|&w| marks.contains(&w) || window::is_own(w) || window::is_owned_by(w, share)) {
        if marks.contains(&w) {
            seen += 1;
        }
        next = window::above(w);
    }
    (seen == marks.len(), next)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use knightsight_desk::Overlay as _;
    use windows::core::w;

    use super::*;
    use crate::{Overlay, Pinboard, Words};

    fn plain_window(x: i32, y: i32) -> HWND {
        unsafe { CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), w!("KnightSight test"), WS_POPUP | WS_VISIBLE, x, y, 320, 200, None, None, None, None).unwrap() }
    }

    fn settle() {
        thread::sleep(Duration::from_millis(150));
    }

    fn placed(overlay: &Overlay) -> Vec<Placed> {
        overlay.inner.shown.lock().unwrap().windows.clone()
    }

    fn board() -> Pinboard {
        Pinboard { tool: Some(Tool::Pin), pen_width: 5.0, notes: Vec::new(), open: None, words: Words::default() }
    }

    #[test]
    fn the_overlays_thread_answers_without_showing_anything() {
        let (overlay, _events) = Overlay::start();
        let asked = Instant::now();
        overlay.step_aside();
        assert!(asked.elapsed() < Duration::from_millis(400));
        overlay.step_back();
        overlay.doing("Taking a screenshot");
        settle();
        assert!(placed(&overlay).is_empty());
    }

    // From here on they open real windows and need an interactive desktop of their own.
    #[test]
    #[ignore = "opens windows on the desktop"]
    fn the_frame_surrounds_a_window_and_follows_it() {
        let h = plain_window(200, 200);
        let (overlay, _events) = Overlay::start();
        overlay.frame(Some(Frame { share: Share::Window(h.0 as isize), shared: true }));
        settle();
        let around = |placed: &[Placed]| placed.iter().map(|p| p.area).reduce(|a, b| Rect::from_edges(a.x.min(b.x), a.y.min(b.y), a.right().max(b.right()), a.bottom().max(b.bottom())));
        let width = (3.0 * window::scale_of(Rect::new(200, 200, 320, 200))).round() as i32;
        assert_eq!(around(&placed(&overlay)), Some(Rect::new(200 - width, 200 - width, 320 + 2 * width, 200 + 2 * width)));
        unsafe { SetWindowPos(h, None, 400, 300, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE).unwrap() };
        settle();
        assert_eq!(around(&placed(&overlay)).map(|r| (r.x, r.y)), Some((400 - width, 300 - width)));
        unsafe { DestroyWindow(h).unwrap() };
    }

    #[test]
    #[ignore = "opens windows on the desktop"]
    fn a_minimised_window_loses_its_frame() {
        let h = plain_window(200, 200);
        let (overlay, _events) = Overlay::start();
        overlay.frame(Some(Frame { share: Share::Window(h.0 as isize), shared: false }));
        settle();
        assert_eq!(placed(&overlay).len(), 4);
        let _ = unsafe { ShowWindow(h, SW_MINIMIZE) };
        settle();
        assert!(placed(&overlay).is_empty());
        unsafe { DestroyWindow(h).unwrap() };
    }

    #[test]
    #[ignore = "opens windows on the desktop"]
    fn a_closed_window_ends_the_share() {
        let h = plain_window(200, 200);
        let (overlay, events) = Overlay::start();
        overlay.frame(Some(Frame { share: Share::Window(h.0 as isize), shared: true }));
        settle();
        unsafe { DestroyWindow(h).unwrap() };
        assert_eq!(events.recv_timeout(Duration::from_secs(2)), Ok(Event::Gone));
        settle();
        assert!(placed(&overlay).is_empty());
    }

    #[test]
    #[ignore = "opens windows on the desktop"]
    fn work_shows_the_label_and_stepping_aside_hides_it_with_the_pinboard() {
        let (overlay, _events) = Overlay::start();
        let area = Rect::new(300, 300, 400, 300);
        overlay.frame(Some(Frame { share: Share::Region(area), shared: true }));
        overlay.pinboard(Some(board()));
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
    #[ignore = "opens windows on the desktop"]
    fn the_arrow_stays_out_of_pictures_of_the_screen() {
        let h = plain_window(200, 200);
        let (overlay, _events) = Overlay::start();
        overlay.frame(Some(Frame { share: Share::Window(h.0 as isize), shared: true }));
        overlay.aim((100, 50), 1);
        settle();
        let arrow = placed(&overlay).into_iter().find(|p| p.unseen_by_captures).expect("the arrow shows");
        assert!(arrow.area.contains(300, 250));
        unsafe { DestroyWindow(h).unwrap() };
    }

    #[test]
    #[ignore = "opens windows on the desktop"]
    fn a_cancelled_picker_answers_with_nothing() {
        let (overlay, events) = Overlay::start();
        overlay.pick(Pick::Region);
        settle();
        overlay.cancel_pick();
        assert_eq!(events.recv_timeout(Duration::from_secs(2)), Ok(Event::Picked(None)));
    }
}
