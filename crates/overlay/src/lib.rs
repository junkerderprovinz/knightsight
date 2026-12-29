//! The windows KnightSight draws over the desktop: the frame around the share with the label of
//! what the assistant is doing, the assistant's pointer, the pickers that choose a share and the
//! pinboard's surface over it. They live on a thread of their own with its own message loop.
//! [`Overlay`] is the handle the rest of the app holds, and [`Event`]s come back on the channel
//! [`Overlay::start`] hands out.
//!
//! The pinboard here is only the surface: it draws the notes it is given and turns the person's
//! clicks and strokes into events. The notes themselves, the editor and the list belong to the
//! shell, which answers an event by sending the pinboard again.

// Only the Windows, Linux and Mac engines draw, so elsewhere the logic of what they draw stands unused.
#![cfg_attr(not(any(windows, target_os = "linux", target_os = "macos")), allow(dead_code))]

#[cfg(any(windows, target_os = "linux", target_os = "macos"))]
mod canvas;
mod colour;
#[cfg(any(windows, target_os = "linux", target_os = "macos"))]
mod draw;
mod glow;
mod motion;
mod picking;
mod pointer;
mod spot;
mod surface;

#[cfg(not(windows))]
mod elsewhere;
#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
use elsewhere as engine;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
use macos as engine;
#[cfg(any(target_os = "linux", target_os = "macos"))]
mod skia;
#[cfg(windows)]
mod win32;
#[cfg(windows)]
use win32 as engine;
#[cfg(target_os = "linux")]
mod portal;
#[cfg(target_os = "linux")]
mod still;
#[cfg(target_os = "linux")]
mod viewer;
#[cfg(target_os = "linux")]
mod x11;
#[cfg(target_os = "linux")]
use x11 as engine;

use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub use knightsight_desk::geometry::Rect;
pub use knightsight_desk::marking::Target;

/// The windows on the overlay's thread. Cloning gives another handle to the same windows, and
/// they close with the last one.
#[derive(Clone)]
pub struct Overlay {
    inner: Arc<Inner>,
}

struct Inner {
    commands: Sender<Command>,
    waker: engine::Waker,
    shown: Arc<Mutex<Shown>>,
}

impl Drop for Inner {
    fn drop(&mut self) {
        self.send(Command::Quit);
    }
}

impl Inner {
    fn send(&self, command: Command) {
        if self.commands.send(command).is_ok() {
            self.waker.wake();
        }
    }
}

impl Overlay {
    /// Starts the overlay's thread. Events arrive on the receiver for as long as a handle lives.
    pub fn start() -> (Overlay, Receiver<Event>) {
        let (commands, inbox) = mpsc::channel();
        let (events, outbox) = mpsc::channel();
        let shown = Arc::new(Mutex::new(Shown::default()));
        let waker = engine::start(inbox, events, Arc::clone(&shown));
        (Overlay { inner: Arc::new(Inner { commands, waker, shown }) }, outbox)
    }

    /// Draws the frame around a share, or takes it away along with the pointer and the pinboard.
    pub fn frame(&self, frame: Option<Frame>) {
        self.inner.send(Command::Frame(frame));
    }

    /// Says what the assistant is doing, in the person's words. The frame pulses and the label
    /// shows above it until a few seconds pass without another request.
    pub fn doing(&self, label: impl Into<String>) {
        self.inner.send(Command::Doing(label.into()));
    }

    /// Lets the person choose what to share. The answer comes as [`Event::Picked`].
    pub fn pick(&self, kind: Pick) {
        self.inner.send(Command::Pick(kind));
    }

    /// Closes an open picker, which answers with nothing picked.
    pub fn cancel_pick(&self) {
        self.inner.send(Command::CancelPick);
    }

    /// Lays the pinboard over the framed share, or takes it away with `None`.
    pub fn pinboard(&self, board: Option<Pinboard>) {
        self.inner.send(Command::Pinboard(board.map(Box::new)));
    }

    /// Makes the badges of a note swell for a moment, so the person finds it on the share.
    pub fn flash(&self, note: u32) {
        self.inner.send(Command::Flash(note));
    }

    fn ask(&self, command: impl FnOnce(Sender<()>) -> Command) {
        let (done, wait) = mpsc::channel();
        self.inner.send(command(done));
        let _ = wait.recv_timeout(Duration::from_millis(500));
    }
}

impl knightsight_desk::Overlay for Overlay {
    fn aim(&self, spot: (i32, i32), clicks: u32) {
        self.inner.send(Command::Aim { spot, clicks });
        std::thread::sleep(Duration::from_millis(motion::Motion::of_system().content() as u64));
    }

    fn keep(&self) {
        self.inner.send(Command::Keep);
    }

    fn step_aside(&self) {
        self.ask(Command::StepAside);
    }

    fn step_back(&self) {
        self.inner.send(Command::StepBack);
    }

    fn lies_over(&self, area: Rect) -> bool {
        let shown = self.inner.shown.lock().unwrap();
        shown.windows.iter().any(|w| !w.unseen_by_captures && !w.area.intersect(area).is_empty())
    }

    fn own_areas(&self) -> Vec<Rect> {
        let shown = self.inner.shown.lock().unwrap();
        shown.windows.iter().filter(|w| w.takes_clicks).map(|w| w.area).collect()
    }
}

/// What the frame goes around.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Share {
    /// A top-level window, by its handle.
    Window(isize),
    /// An area of the screen in screen pixels, which is also how a whole screen is shared.
    Region(Rect),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Frame {
    pub share: Share,
    /// Grey while the share is only chosen, in the accent once the assistant may use it.
    pub shared: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pick {
    /// The window under the pointer lights up, and a click picks it.
    Window,
    /// A rectangle dragged across the screens.
    Region,
    /// One whole screen, each showing `hint` in the person's words.
    Screen { hint: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Picked {
    Window(isize),
    Region(Rect),
    /// Counted from 1 in the order Windows lists the screens.
    Screen { number: usize, area: Rect },
}

#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// What the picker closed with, `None` when the person cancelled.
    Picked(Option<Picked>),
    /// The framed window has closed, so the share has ended.
    Gone,
    /// A new note starts with this mark, and the open note, if any, is dropped as it was.
    Began(Mark),
    /// The open note gets one more mark, made with Shift held.
    Added(Mark),
    /// The pen drew one more stroke into the open note's last drawing.
    Drew(Stroke),
    /// Shift and a click on a mark of the open note take it away, by its place in the note.
    Removed(usize),
    /// A click on a saved note's mark opens that note.
    Opened(u32),
    /// The open note has unsaved changes, so a click elsewhere hands the focus back to its card.
    FocusNote,
    /// A key the shell answers, pressed while the pinboard had the focus.
    Key(Key),
    /// The person closed the pinboard's own window, which it has where nothing can be drawn
    /// over the share.
    Dismissed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    /// N, P, B or S: the shell picks the tool, or puts it down when it is already in hand.
    Tool(Tool),
    Escape,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    /// The element under the pointer, which the wheel and the arrow keys grow out and back.
    Mark,
    Pin,
    Area,
    Pen,
}

/// The pinboard as the shell holds it. Marks count in the share's own units: pixels at 96 DPI
/// from its top left corner, so they keep their spot when a window moves to a denser screen.
#[derive(Debug, Clone, PartialEq)]
pub struct Pinboard {
    /// `None` while every tool is put down, when only the marks of the notes take clicks.
    pub tool: Option<Tool>,
    /// The width of the pen's next stroke, from 1 to 24.
    pub pen_width: f32,
    pub notes: Vec<Note>,
    /// The note in the editor, saved or new.
    pub open: Option<OpenNote>,
    pub words: Words,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Note {
    pub number: u32,
    pub text: String,
    pub marks: Vec<Mark>,
}

/// The note being written. Its marks show in place of the saved ones while it is open.
#[derive(Debug, Clone, PartialEq)]
pub struct OpenNote {
    /// The note's own number, or the next free one for a note not saved yet.
    pub number: u32,
    pub marks: Vec<Mark>,
    /// Words or marks changed since it opened, so a stray click must not lose them.
    pub unsaved: bool,
    /// It was never saved, so its marks wear a plus instead of the number.
    pub fresh: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Mark {
    /// A spot without a size.
    Pin { x: f32, y: f32 },
    Area(Bounds),
    /// An element of the share, with the box it had when it was marked.
    Element(Bounds, Target),
    Drawing(Vec<Stroke>),
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Bounds {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// One line drawn with the pen, its width in share units like its points.
#[derive(Debug, Clone, PartialEq)]
pub struct Stroke {
    pub width: f32,
    pub points: Vec<(f32, f32)>,
}

/// The pinboard's words in the person's language.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Words {
    /// Under the element about to be marked, when there is one around it.
    pub walk_up: String,
    /// For a window without elements, which is marked by dragging a box instead.
    pub no_parts: String,
    /// The quotation marks around an element's name.
    pub quotes: (String, String),
    /// The title of the pinboard's own window, where it has one.
    pub window: String,
}

impl Default for Words {
    fn default() -> Self {
        Words {
            walk_up: "Scroll up or press ↑ for the part around it".to_owned(),
            no_parts: "This window shows no elements here. Drag a box instead, just like with Area (B).".to_owned(),
            quotes: ("\"".to_owned(), "\"".to_owned()),
            window: "Pinboard".to_owned(),
        }
    }
}

enum Command {
    Frame(Option<Frame>),
    Doing(String),
    Pick(Pick),
    CancelPick,
    Pinboard(Option<Box<Pinboard>>),
    Flash(u32),
    Aim { spot: (i32, i32), clicks: u32 },
    Keep,
    StepAside(Sender<()>),
    StepBack,
    Quit,
}

/// The overlay's windows as its thread last placed them, for the desk to ask about without a
/// round trip.
#[derive(Debug, Default)]
struct Shown {
    windows: Vec<Placed>,
}

#[derive(Debug, Clone, Copy)]
struct Placed {
    area: Rect,
    /// Kept out of pictures copied off the screen.
    unseen_by_captures: bool,
    takes_clicks: bool,
}
