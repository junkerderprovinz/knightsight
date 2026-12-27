//! The overlay in a Wayland session, where a program cannot lay windows of its own over the
//! others. The desktop's dialog picks the share and the desktop itself shows that it runs, so
//! no frame is drawn. A region is dragged on a still of the screen the dialog chose, and the
//! pinboard lies over a still of the share, each in a window of KnightSight's own.

use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use knightsight_desk::Shot;
use knightsight_desk::marking::Marking;
use knightsight_desk::x11;
use knightsight_wayland::{Chosen, Kind, PortalDesk};

use crate::colour::Theme;
use crate::draw::{self, Fonts};
use crate::elsewhere::Waker;
use crate::picking::Drag;
use crate::surface::{Outcome, Surface};
use crate::viewer::{Input, Place, Viewer};
use crate::still::{dimmed, over};
use crate::x11::{Reading, dark_theme, press_of};
use crate::{Command, Event, Pick, Picked, Placed, Rect, Share, Shown};

const TICK: Duration = Duration::from_millis(30);
const WATCH: Duration = Duration::from_millis(250);
/// Long enough for the desktop to send a frame of the screen without the pinboard's window.
const STEP_AWAY: Duration = Duration::from_millis(300);
const LEFT: u32 = 1;
const RIGHT: u32 = 3;
const ESCAPE: u32 = 0xFF1B;

pub fn start(commands: Receiver<Command>, events: Sender<Event>, shown: Arc<Mutex<Shown>>) -> Waker {
    thread::Builder::new()
        .name("knightsight-overlay".into())
        .spawn(move || {
            let (input, inputs) = mpsc::channel();
            let mut engine = Engine::new(events, shown, input);
            let mut watched = Instant::now();
            loop {
                match commands.recv_timeout(TICK) {
                    Ok(Command::Quit) | Err(RecvTimeoutError::Disconnected) => break,
                    Ok(command) => engine.command(command),
                    Err(RecvTimeoutError::Timeout) => {}
                }
                while let Ok(input) = inputs.try_recv() {
                    engine.input(input);
                }
                engine.tick();
                if watched.elapsed() >= WATCH {
                    watched = Instant::now();
                    engine.watch();
                }
            }
        })
        .expect("the overlay's thread starts");
    Waker
}

/// A region dragged on a still of one screen, in the still's pixels.
struct RegionPicker {
    viewer: Viewer,
    still: Shot,
    /// The screen among the screens, in logical units.
    screen: Rect,
    drag: Drag,
}

struct Board {
    viewer: Viewer,
    still: Shot,
    share: Share,
}

struct Engine {
    events: Sender<Event>,
    shown: Arc<Mutex<Shown>>,
    input: Sender<Input>,
    framed: Option<Share>,
    picker: Option<RegionPicker>,
    board: Option<Board>,
    surface: Surface,
    clock: Instant,
    theme: Theme,
    fonts: Option<Fonts>,
    parts: (Sender<Reading>, Receiver<Reading>),
}

impl Engine {
    fn new(events: Sender<Event>, shown: Arc<Mutex<Shown>>, input: Sender<Input>) -> Engine {
        Engine {
            events,
            shown,
            input,
            framed: None,
            picker: None,
            board: None,
            surface: Surface::default(),
            clock: Instant::now(),
            theme: Theme::new(dark_theme()),
            fonts: None,
            parts: mpsc::channel(),
        }
    }

    fn now(&self) -> f64 {
        self.clock.elapsed().as_millis() as f64
    }

    fn command(&mut self, command: Command) {
        match command {
            Command::Pick(kind) => {
                self.close_picker(None);
                self.pick(&kind);
            }
            Command::CancelPick => self.close_picker(None),
            Command::Frame(frame) => {
                self.framed = frame.map(|f| f.share);
                if self.board.as_ref().is_some_and(|b| Some(b.share) != self.framed) {
                    self.close_board();
                }
            }
            Command::Pinboard(board) => {
                self.surface.show(board.map(|b| *b));
                match (self.surface.board().is_some(), self.board.is_some()) {
                    (true, false) => self.open_board(),
                    (false, true) => self.close_board(),
                    _ => {}
                }
                self.draw();
            }
            Command::Flash(note) => {
                self.surface.flash(note, self.now());
                self.draw();
            }
            Command::StepAside(done) => {
                if let Some(board) = &self.board {
                    board.viewer.set_shown(false);
                    thread::sleep(STEP_AWAY);
                }
                let _ = done.send(());
            }
            Command::StepBack => {
                if let Some(board) = &self.board {
                    board.viewer.set_shown(true);
                }
            }
            Command::Doing(_) | Command::Aim { .. } | Command::Keep | Command::Quit => {}
        }
    }

    fn pick(&mut self, kind: &Pick) {
        let picked = match kind {
            Pick::Window => knightsight_wayland::choose(Kind::Window).ok().flatten().map(|chosen| Picked::Window(chosen.id)),
            Pick::Screen { .. } => knightsight_wayland::choose(Kind::Screen).ok().flatten().map(|chosen| Picked::Screen { number: number(chosen.area), area: chosen.area }),
            Pick::Region => match knightsight_wayland::choose(Kind::Screen) {
                Ok(Some(chosen)) => match self.open_picker(&chosen) {
                    Some(picker) => {
                        self.picker = Some(picker);
                        return;
                    }
                    None => {
                        knightsight_wayland::release();
                        None
                    }
                },
                _ => None,
            },
        };
        let _ = self.events.send(Event::Picked(picked));
    }

    fn open_picker(&self, chosen: &Chosen) -> Option<RegionPicker> {
        let still = PortalDesk::region(chosen.area, ())?.shot().ok()?;
        let size = (still.width as i32, still.height as i32);
        let viewer = Viewer::open(Place::Screen(chosen.area), size, self.input.clone());
        let whole = Rect::new(0, 0, size.0, size.1);
        viewer.show(dimmed(&still, whole, Rect::default()), size);
        Some(RegionPicker { viewer, still, screen: chosen.area, drag: Drag::default() })
    }

    /// Closes the region picker with what it picked. A screen cast for nothing picked ends.
    fn close_picker(&mut self, picked: Option<Picked>) {
        if self.picker.take().is_some() {
            if picked.is_none() {
                knightsight_wayland::release();
            }
            let _ = self.events.send(Event::Picked(picked));
        }
    }

    fn open_board(&mut self) {
        let Some(share) = self.framed else { return };
        let Some(desk) = desk(share) else { return };
        let Ok(still) = desk.shot() else { return };
        let density = desk.density();
        let area = Rect::new(0, 0, still.width as i32, still.height as i32);
        self.surface.place(area, density, density);
        let logical = ((area.width as f32 / density).round() as i32, (area.height as f32 / density).round() as i32);
        let title = self.surface.board().map(|b| b.words.window.clone()).unwrap_or_default();
        let viewer = Viewer::open(Place::Window { title, size: logical }, (area.width, area.height), self.input.clone());
        self.board = Some(Board { viewer, still, share });
        self.publish();
    }

    fn close_board(&mut self) {
        self.board = None;
        self.publish();
    }

    /// While the pinboard's window is open it may lie anywhere over a shared region, as the
    /// desktop does not tell where.
    fn publish(&self) {
        let open = self.board.is_some().then_some(Placed { area: Rect::new(i32::MIN / 2, i32::MIN / 2, i32::MAX, i32::MAX), unseen_by_captures: false, takes_clicks: false });
        self.shown.lock().unwrap().windows = open.into_iter().collect();
    }

    fn draw(&mut self) {
        let k = self.surface.k;
        if self.board.is_none() || self.surface.area.is_empty() {
            return;
        }
        if self.fonts.as_ref().is_none_or(|f| f.k != k) {
            self.fonts = Fonts::new(k);
        }
        let (Some(board), Some(fonts)) = (&self.board, &self.fonts) else { return };
        let scene = self.surface.scene(self.clock.elapsed().as_millis() as f64);
        let area = self.surface.area;
        if let Some(canvas) = draw::pinboard(&scene, area, self.surface.density, fonts, self.theme) {
            board.viewer.show(over(&canvas.bgra(255), &board.still), (area.width, area.height));
        }
    }

    fn input(&mut self, input: Input) {
        if self.picker.is_some() {
            self.pick_input(input);
            return;
        }
        let Some(board) = &self.board else { return };
        let outcome = match input {
            Input::Press { at, button: LEFT, shift } => self.surface.press(at, shift),
            Input::Released { at, button: LEFT } => self.surface.released(at),
            Input::Moved(at) => {
                board.viewer.set_cursor(self.surface.cursor(at));
                let outcome = self.surface.moved(at);
                self.read_parts(true);
                outcome
            }
            Input::Wheel { up } => self.surface.wheel(up),
            Input::Key(keysym) => match press_of(keysym) {
                Some(press) => self.surface.key(press),
                None => return,
            },
            Input::Closed => {
                let _ = self.events.send(Event::Dismissed);
                return;
            }
            Input::Press { .. } | Input::Released { .. } => return,
        };
        self.apply(outcome);
    }

    fn pick_input(&mut self, input: Input) {
        let Some(picker) = &mut self.picker else { return };
        let whole = Rect::new(0, 0, picker.still.width as i32, picker.still.height as i32);
        match input {
            Input::Press { at, button: LEFT, .. } => picker.drag.press(at),
            Input::Moved(at) => {
                if picker.drag.move_to(at) {
                    picker.viewer.show(dimmed(&picker.still, whole, picker.drag.selection), (whole.width, whole.height));
                }
            }
            Input::Released { at, button: LEFT } if picker.drag.is_active() => {
                let picked = picker.drag.release(at).map(|r| Picked::Region(to_screen(r, whole, picker.screen)));
                self.close_picker(picked);
            }
            Input::Press { button: RIGHT, .. } | Input::Key(ESCAPE) | Input::Closed => self.close_picker(None),
            _ => {}
        }
    }

    fn apply(&mut self, outcome: Outcome) {
        if let Some(event) = outcome.event {
            let _ = self.events.send(event);
        }
        if outcome.beep
            && let Some(board) = &self.board
        {
            board.viewer.beep();
        }
        if outcome.redraw {
            self.draw();
        }
    }

    // Off this thread, since another program may take its time to answer.
    fn read_parts(&mut self, moved: bool) {
        let Some(area) = self.surface.read_parts(self.now(), moved) else { return };
        let Some(board) = &self.board else { return };
        let (share, found) = (board.share, self.parts.0.clone());
        thread::spawn(move || {
            let parts = desk(share).and_then(|desk| desk.parts()).unwrap_or_default();
            let _ = found.send((parts, area));
        });
    }

    fn tick(&mut self) {
        let now = self.now();
        let mut redraw = self.surface.animating();
        while let Ok((parts, at)) = self.parts.1.try_recv() {
            if self.surface.took_parts(parts, at, now) {
                redraw = true;
            } else {
                self.read_parts(false);
            }
        }
        if self.board.is_some() {
            self.read_parts(false);
        }
        if redraw {
            self.draw();
        }
    }

    fn watch(&mut self) {
        if self.framed.is_some_and(ended) {
            self.framed = None;
            self.close_board();
            let _ = self.events.send(Event::Gone);
        }
    }
}

fn desk(share: Share) -> Option<PortalDesk> {
    match share {
        Share::Window(id) => PortalDesk::window(id),
        Share::Region(area) => PortalDesk::region(area, ()),
    }
}

/// A rectangle of a screen's still among the screens, in the logical units the desktop places
/// them in.
fn to_screen(r: Rect, still: Rect, screen: Rect) -> Rect {
    let (kx, ky) = (f64::from(screen.width) / f64::from(still.width), f64::from(screen.height) / f64::from(still.height));
    let x = |v: i32| (f64::from(v) * kx).round() as i32;
    let y = |v: i32| (f64::from(v) * ky).round() as i32;
    Rect::new(screen.x + x(r.x), screen.y + y(r.y), x(r.width), y(r.height))
}

/// Where a screen stands among the screens, counted from 1.
fn number(area: Rect) -> usize {
    number_among(x11::screens(), knightsight_wayland::screens, area)
}

// Xwayland, where it runs, lists the screens in the desktop's own layout. A Flatpak on Wayland
// gets no X11 at all, so there the compositor lists them.
fn number_among(x11: Vec<Rect>, wayland: impl FnOnce() -> Vec<Rect>, area: Rect) -> usize {
    let screens = if x11.is_empty() { wayland() } else { x11 };
    screens.iter().position(|s| (s.x, s.y) == (area.x, area.y)).map_or(1, |i| i + 1)
}

fn ended(share: Share) -> bool {
    match share {
        Share::Window(id) => !knightsight_wayland::is_running(id),
        Share::Region(area) => PortalDesk::region(area, ()).is_none_or(|desk| desk.is_gone()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_screen_counts_among_the_wayland_outputs_where_x11_lists_none() {
        let outputs = vec![Rect::new(0, 0, 1920, 1080), Rect::new(1920, 0, 2560, 1440)];
        assert_eq!(number_among(Vec::new(), || outputs, Rect::new(1920, 0, 2560, 1440)), 2);
    }

    #[test]
    fn a_screen_counts_among_the_x11_screens_where_there_are_some() {
        let x11 = vec![Rect::new(1920, 0, 2560, 1440), Rect::new(0, 0, 1920, 1080)];
        assert_eq!(number_among(x11, Vec::new, Rect::new(1920, 0, 2560, 1440)), 1);
    }

    #[test]
    fn a_region_dragged_on_a_dense_still_lands_among_the_screens_in_logical_units() {
        let screen = Rect::new(1920, 0, 1280, 720);
        assert_eq!(to_screen(Rect::new(200, 100, 640, 360), Rect::new(0, 0, 2560, 1440), screen), Rect::new(2020, 50, 320, 180));
    }
}
