//! A share chosen in the desktop's own dialog, looked at in its frames and driven through the
//! RemoteDesktop portal. One cast runs at a time: choosing again ends the one before.

use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use knightsight_desk::geometry::{self, Found, Rect, Stream};
use knightsight_desk::keysym::{self, Keysym};
use knightsight_desk::marking::{Marking, Part};
use knightsight_desk::{Action, Desk, Look, Overlay, Refusal, Shot, atspi};

use crate::frames::{Frame, Frames};
use crate::portal::{self, Failure, Session};

const BTN_LEFT: i32 = 0x110;
const BTN_RIGHT: i32 = 0x111;
/// How long the pointer gets to reach a spot before the click.
const SETTLE: Duration = Duration::from_millis(100);
const FIRST_FRAME: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Window,
    Screen,
}

/// What the person chose in the dialog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chosen {
    /// Names the cast to [`window`] and [`PortalDesk::window`].
    pub id: isize,
    /// A window's title as its accessibility tree tells it, empty when that stays unclear.
    pub title: String,
    /// A window's size from the origin, or a screen's place among the screens. The portal only
    /// tells where a screen lies.
    pub area: Rect,
}

// The frames stop before the session closes under them.
struct Cast {
    id: isize,
    kind: Kind,
    title: String,
    frames: Frames,
    session: Session,
}

impl Cast {
    /// The frame against the desktop's logical units, which pointer motion counts in.
    fn stream(&self, frame: &Frame) -> Stream {
        let (w, h) = logical_size(&self.session, frame);
        Stream { filled: frame.area, logical: (f64::from(w), f64::from(h)) }
    }

    /// The title to tell the window by in the accessibility tree, where the portal gave one.
    fn named(&self) -> Option<&str> {
        Some(self.title.as_str()).filter(|t| !t.is_empty())
    }
}

static CURRENT: Mutex<Option<Arc<Cast>>> = Mutex::new(None);

fn current() -> Option<Arc<Cast>> {
    CURRENT.lock().unwrap_or_else(PoisonError::into_inner).clone()
}

/// Opens the desktop's dialog and waits for the share's first frame. `None` when the person
/// closed the dialog.
pub fn choose(kind: Kind) -> Result<Option<Chosen>, Refusal> {
    static IDS: AtomicIsize = AtomicIsize::new(1);
    let refused = || Refusal::new("This desktop does not let programs share the screen.");
    let session = match Session::open(if kind == Kind::Window { portal::WINDOW } else { portal::MONITOR }) {
        Ok(session) => session,
        Err(Failure::Cancelled) => return Ok(None),
        Err(Failure::Refused) => return Err(refused()),
    };
    let fd = session.pipewire().map_err(|_| refused())?;
    let frames = Frames::start(fd, session.node, kind == Kind::Window).map_err(|_| refused())?;
    let until = Instant::now() + FIRST_FRAME;
    let frame = loop {
        if let Some(frame) = frames.frame() {
            break frame;
        }
        if Instant::now() > until {
            return Err(Refusal::new("The desktop sent no picture of the share."));
        }
        thread::sleep(Duration::from_millis(50));
    };
    let size = (frame.area.width, frame.area.height);
    let (title, area) = match kind {
        Kind::Window => (in_tree(&session, &frame, |size| atspi::read(None, None, size)).map(|(c, ..)| c.title).unwrap_or_default(), Rect::new(0, 0, size.0, size.1)),
        Kind::Screen => {
            let (x, y) = session.stream.position.unwrap_or((0, 0));
            let (width, height) = session.stream.size.unwrap_or(size);
            (String::new(), Rect::new(x, y, width, height))
        }
    };
    let id = IDS.fetch_add(1, Ordering::Relaxed);
    *CURRENT.lock().unwrap_or_else(PoisonError::into_inner) = Some(Arc::new(Cast { id, kind, title: title.clone(), session, frames }));
    Ok(Some(Chosen { id, title, area }))
}

/// Ends the cast, which takes the desktop's sharing notice away.
pub fn release() {
    CURRENT.lock().unwrap_or_else(PoisonError::into_inner).take();
}

/// Whether the cast chosen as `id` still runs, without looking at its frames.
pub fn is_running(id: isize) -> bool {
    current().is_some_and(|c| c.id == id && !c.session.is_closed())
}

/// A chosen window's title and size, `None` once its cast has ended.
pub fn window(id: isize) -> Option<(String, Rect)> {
    let cast = current().filter(|c| c.id == id && !c.session.is_closed())?;
    let frame = cast.frames.frame()?;
    Some((cast.title.clone(), Rect::new(0, 0, frame.area.width, frame.area.height)))
}

pub struct PortalDesk {
    cast: Arc<Cast>,
    /// The part of a screen shared, among the screens in logical units.
    region: Option<Rect>,
    /// Keys go wherever the keyboard focus is, so they wait for a click into the share.
    clicked: bool,
    /// The pinboard's window, which the cast of a screen shows wherever it lies.
    overlay: Box<dyn Overlay>,
}

impl PortalDesk {
    /// The window chosen as `id`, while its cast runs.
    pub fn window(id: isize) -> Option<PortalDesk> {
        let cast = current().filter(|c| c.id == id && c.kind == Kind::Window)?;
        Some(PortalDesk { cast, region: None, clicked: false, overlay: Box::new(()) })
    }

    /// A part of the screen that the running cast shows, or all of it. Its pictures are taken
    /// with the overlay stepped aside.
    pub fn region(area: Rect, overlay: impl Overlay + 'static) -> Option<PortalDesk> {
        let cast = current().filter(|c| c.kind == Kind::Screen)?;
        Some(PortalDesk { cast, region: Some(area), clicked: false, overlay: Box::new(overlay) })
    }

    pub fn title(&self) -> String {
        self.cast.title.clone()
    }

    /// Whether the desktop has ended the cast, as it does when the person stops it there.
    pub fn is_gone(&self) -> bool {
        self.cast.session.is_closed()
    }

    pub fn shot(&self) -> Result<Shot, Refusal> {
        let frame = self.clear_frame()?;
        Ok(frame.cut(self.area(&frame)))
    }

    /// The newest frame without the overlay in it.
    fn clear_frame(&self) -> Result<Frame, Refusal> {
        if !self.region.is_some_and(|r| self.overlay.lies_over(r)) {
            return self.frame();
        }
        self.overlay.step_aside();
        let frame = self.frame();
        self.overlay.step_back();
        frame
    }

    /// Frames come in pixels, while the desktop places screens in logical units.
    pub fn density(&self) -> f32 {
        self.frame().ok().map_or(1.0, |frame| self.cast.stream(&frame).density() as f32)
    }

    fn frame(&self) -> Result<Frame, Refusal> {
        if self.is_gone() {
            return Err(Refusal::new("The desktop ended the share."));
        }
        self.cast.frames.frame().ok_or_else(|| Refusal::new("The desktop has not sent a picture of the share yet."))
    }

    /// The share in the frame's pixels.
    fn area(&self, frame: &Frame) -> Rect {
        let Some(region) = self.region else { return frame.area };
        let (x, y) = self.cast.session.stream.position.unwrap_or((0, 0));
        self.cast.stream(frame).to_frame(Rect { x: region.x - x, y: region.y - y, ..region }).intersect(frame.area)
    }

    /// The window's controls in frame pixels. The portal tells nothing about where a region's
    /// screen lies among the windows, so only a window is read, by its title where it has one.
    fn controls(&self, frame: &Frame) -> Option<Vec<Found>> {
        if self.region.is_some() {
            return None;
        }
        let (controls, size, stream) = in_tree(&self.cast.session, frame, |size| atspi::read(None, self.cast.named(), size))?;
        let (dx, dy) = controls.cast_offset(size);
        Some(controls.found.into_iter().map(|f| Found { bounds: stream.to_frame(Rect { x: f.bounds.x + dx, y: f.bounds.y + dy, ..f.bounds }), ..f }).collect())
    }

    /// Moves the pointer to a point of the last look's picture.
    fn point(&self, x: f64, y: f64) -> Result<(), Refusal> {
        if !self.cast.session.can_point() {
            return Err(Refusal::new("This desktop lets KnightSight look, but not click or type."));
        }
        let frame = self.frame()?;
        let spot = geometry::to_screen(self.area(&frame), x, y)?;
        let (x, y) = self.cast.stream(&frame).to_logical(spot);
        self.cast.session.move_to(x, y).map_err(|_| stopped(false))?;
        thread::sleep(SETTLE);
        Ok(())
    }

    fn click(&mut self, x: f64, y: f64, right: bool, double: bool) -> Result<String, Refusal> {
        self.point(x, y)?;
        let button = if right { BTN_RIGHT } else { BTN_LEFT };
        for _ in 0..if double { 2 } else { 1 } {
            for down in [true, false] {
                self.cast.session.button(button, down).map_err(|_| stopped(true))?;
                thread::sleep(Duration::from_millis(30));
            }
        }
        self.clicked = true;
        Ok("Clicked. The desktop moved the pointer there.".to_owned())
    }

    fn scroll(&self, x: f64, y: f64, amount: f64) -> Result<String, Refusal> {
        self.point(x, y)?;
        self.cast.session.scroll(amount.round_ties_even() as i32).map_err(|_| stopped(true))?;
        Ok("Scrolled. The desktop moved the pointer there.".to_owned())
    }

    fn keys_allowed(&self) -> Result<(), Refusal> {
        if !self.cast.session.can_type() {
            return Err(Refusal::new("This desktop lets KnightSight look, but not type."));
        }
        if !self.clicked {
            return Err(Refusal::new("Keys go to the window last clicked inside the share, and nothing has been clicked there yet."));
        }
        Ok(())
    }

    fn stroke(&self, held: &[Keysym], key: Keysym, sent: &mut bool) -> Result<(), Refusal> {
        let session = &self.cast.session;
        let press = |keysym, down, sent: &mut bool| {
            session.key(keysym, down).map_err(|_| stopped(*sent))?;
            *sent = true;
            Ok::<_, Refusal>(())
        };
        for &m in held {
            press(m, true, sent)?;
        }
        press(key, true, sent)?;
        press(key, false, sent)?;
        for &m in held.iter().rev() {
            press(m, false, sent)?;
        }
        // GNOME can apply the release of a modifier after the keys that follow it, which then
        // arrive as Ctrl+Return or Ctrl+Shift+A.
        thread::sleep(Duration::from_millis(if held.is_empty() { 5 } else { 100 }));
        Ok(())
    }

    fn type_text(&self, text: &str) -> Result<String, Refusal> {
        self.keys_allowed()?;
        let mut sent = false;
        for c in text.chars().filter(|&c| c != '\r') {
            self.stroke(&[], keysym::char_keysym(c), &mut sent)?;
        }
        Ok("Typed.".to_owned())
    }

    fn press(&self, keys: &str) -> Result<String, Refusal> {
        let chord = keysym::chord(keys)?;
        self.keys_allowed()?;
        self.stroke(&chord.held, chord.key, &mut false)?;
        Ok("Pressed.".to_owned())
    }
}

/// The stream's size in logical units, as the portal gives it.
fn logical_size(session: &Session, frame: &Frame) -> (i32, i32) {
    session.stream.size.unwrap_or((frame.area.width, frame.area.height))
}

/// What `read` finds of the shared window in its accessibility tree, with the size it was found
/// by and the frame against that size. The size the portal gives a window's stream need not
/// match the window's frame in the tree, so the size of the picture is tried as well.
fn in_tree<T>(session: &Session, frame: &Frame, read: impl Fn((i32, i32)) -> Option<T>) -> Option<(T, (i32, i32), Stream)> {
    let logical = logical_size(session, frame);
    let pictured = (frame.area.width, frame.area.height);
    let sizes = if logical == pictured { vec![logical] } else { vec![logical, pictured] };
    sizes.into_iter().find_map(|(w, h)| read((w, h)).map(|found| (found, (w, h), Stream { filled: frame.area, logical: (f64::from(w), f64::from(h)) })))
}

fn stopped(delivered: bool) -> Refusal {
    Refusal { delivered, ..Refusal::new("The desktop stopped taking input for the share.") }
}

impl Marking for PortalDesk {
    /// The window's elements in the pixels of its picture. Only a window is read, as for a look.
    fn parts(&self) -> Option<Vec<Part>> {
        if self.region.is_some() {
            return None;
        }
        let frame = self.frame().ok()?;
        let (parts, size, stream) = in_tree(&self.cast.session, &frame, |size| atspi::parts(None, self.cast.named(), size))?;
        let (dx, dy) = atspi::cast_offset(parts.first()?.bounds, size);
        let origin = frame.area;
        Some(
            parts
                .into_iter()
                .map(|p| {
                    let r = stream.to_frame(Rect { x: p.bounds.x + dx, y: p.bounds.y + dy, ..p.bounds });
                    Part { bounds: Rect { x: r.x - origin.x, y: r.y - origin.y, ..r }, ..p }
                })
                .collect(),
        )
    }
}

impl Desk for PortalDesk {
    fn look(&mut self) -> Result<Look, Refusal> {
        let frame = self.clear_frame()?;
        let area = self.area(&frame);
        let shot = frame.cut(area);
        let (width, height) = geometry::picture_size(shot.width as i32, shot.height as i32);
        let elements = self.controls(&frame).map(|found| geometry::arrange(&found, area, geometry::scale(area.width, area.height))).unwrap_or_default();
        Ok(Look { png: shot.png(width, height), width, height, title: self.title(), note: None, elements })
    }

    fn act(&mut self, action: &Action) -> Result<String, Refusal> {
        match action {
            Action::Click { x, y, right, double, .. } => self.click(*x, *y, *right, *double),
            Action::Scroll { x, y, amount } => self.scroll(*x, *y, *amount),
            Action::Type(text) => self.type_text(text),
            Action::Key(keys) => self.press(keys),
        }
    }
}
