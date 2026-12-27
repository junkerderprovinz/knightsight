//! The engine under the KnightSight panel: one shared window that the assistant looks at and
//! acts on through the line protocol. [`Desk`] is the seam between the request loop in
//! [`serve`] and the platform that owns the window.

#[cfg(target_os = "linux")]
pub mod atspi;
#[cfg(any(windows, target_os = "linux"))]
mod chord;
pub mod geometry;
#[cfg(target_os = "linux")]
pub mod keysym;
#[cfg(any(target_os = "macos", test))]
pub mod macos;
pub mod marking;
mod serve;
mod shot;
#[cfg(windows)]
pub mod win32;
#[cfg(target_os = "linux")]
pub mod x11;

use std::fmt;

use geometry::Rect;

pub use knightsight_protocol::{Element, Launch};
pub use serve::{NOTHING_SHARED, Pinboard, Share, answer, for_own_desk, serve};
pub use shot::Shot;

/// One shared window, as the platform sees it.
pub trait Desk {
    /// A fresh picture of the share and the controls on it.
    fn look(&mut self) -> Result<Look, Refusal>;

    /// Carries out one action and says how it went, in words for the assistant.
    fn act(&mut self, action: &Action) -> Result<String, Refusal>;

    /// Starts a program or opens a page. Only the own desk does, since anywhere else it would
    /// start on the person's screen.
    fn start(&mut self, _launch: &Launch) -> Result<String, Refusal> {
        Err(Refusal::new("Programs start only on the own desk, and this share lies on the person's screen."))
    }
}

/// What the app shows over the share while the desk works in it.
pub trait Overlay: Send {
    /// Lets the assistant's pointer reach a spot, in pixels from the share's top left corner,
    /// and returns once it is there. `clicks` is zero for scrolling and typing.
    fn aim(&self, _spot: (i32, i32), _clicks: u32) {}

    /// Holds the pointer where it stands while keys go in, instead of letting it fade out.
    fn keep(&self) {}

    /// Takes the app's own windows out of the way until [`Overlay::step_back`]: of real input,
    /// and of a picture copied off the screen.
    fn step_aside(&self) {}

    fn step_back(&self) {}

    /// Whether one of the app's windows shows inside this screen area.
    fn lies_over(&self, _area: Rect) -> bool {
        false
    }

    /// The app's own windows that would take a click, in screen pixels. In a shared region
    /// whatever shows at a point takes the input, so a point on one of them is refused.
    fn own_areas(&self) -> Vec<Rect> {
        Vec::new()
    }
}

impl Overlay for () {}

#[derive(Debug, Clone, PartialEq)]
pub struct Look {
    /// The picture as PNG, scaled down to [`geometry::picture_size`].
    pub png: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub title: String,
    pub note: Option<String>,
    /// The controls in the picture's pixels, numbered by [`geometry::arrange`].
    pub elements: Vec<Element>,
}

/// Points count in the pixels of the last look's picture.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    Click { x: f64, y: f64, right: bool, double: bool, foreground: bool },
    Scroll { x: f64, y: f64, amount: f64 },
    Type(String),
    Key(String),
}

/// Why a request was turned down, in the words the assistant reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    pub message: String,
    /// Some of the input went out before the refusal and may have reached the window.
    pub delivered: bool,
}

impl Refusal {
    pub fn new(message: impl Into<String>) -> Self {
        Refusal { message: message.into(), delivered: false }
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for Refusal {}
