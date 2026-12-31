//! A screen of the assistant's own. The person works in front on another one, so everything
//! here goes to the programs in the background, and nothing waits for a pause in their input.

use std::thread;
use std::time::Duration;

use super::desk::{NO_INPUT, NO_SCREEN, allowed_input, allowed_screen};
use super::input::{Input, Route};
use super::layout::SystemLayout;
use super::press::Answer;
use super::rules::{self, WindowInfo};
use super::{ax, capture, keys, post, roles, windows};
use crate::geometry::{self, Rect};
use crate::{Action, Desk, Launch, Look, Refusal};

/// The programs that run on the screen.
pub trait Programs {
    fn has(&self, pid: i32) -> bool;

    fn start(&mut self, launch: &Launch) -> Result<String, Refusal>;

    /// Shows the next program in place of the one that shows.
    fn next(&mut self);
}

pub struct Alone<P> {
    display: u32,
    title: String,
    programs: P,
}

impl<P: Programs> Alone<P> {
    /// The screen shows one point as one pixel.
    pub fn new(display: u32, title: impl Into<String>, programs: P) -> Self {
        Alone { display, title: title.into(), programs }
    }

    /// Moves when the person rearranges their screens.
    fn area(&self) -> Rect {
        windows::display_bounds(self.display)
    }

    /// The window that shows on top, which keys go to.
    fn front(&self) -> Option<WindowInfo> {
        let area = self.area();
        windows::visible().into_iter().find(|w| w.layer == 0 && w.alpha > 0.0 && self.programs.has(w.pid) && !w.bounds.intersect(area).is_empty())
    }

    fn key_target(&self) -> Result<WindowInfo, Refusal> {
        self.front().ok_or_else(|| Refusal::new("No window is open on the own desk yet. Start a program first."))
    }

    /// The window a click at this point of the picture lands on, and the point on the screen.
    fn target(&self, x: f64, y: f64) -> Result<(WindowInfo, (i32, i32)), Refusal> {
        let area = self.area();
        let at = rules::to_points(area, scale(area), x, y)?;
        let visible = windows::visible();
        let target = rules::own_at(&visible, |pid| self.programs.has(pid), at.0, at.1);
        Ok((target.cloned().ok_or_else(|| Refusal::new("No program of the own desk lies at this point."))?, at))
    }
}

fn scale(area: Rect) -> f64 {
    rules::picture_scale(area, 1.0)
}

/// A menu would close if its window were told that it has the keyboard.
fn focus(target: &WindowInfo) {
    if target.layer == 0 {
        post::focus(target);
    }
}

impl<P: Programs> Desk for Alone<P> {
    fn look(&mut self) -> Result<Look, Refusal> {
        if !allowed_screen() {
            return Err(Refusal::new(NO_SCREEN));
        }
        let area = self.area();
        let shot = capture::region(area, 1.0)?;
        let (width, height) = rules::picture_size(area, scale(area));
        let nodes = self.front().and_then(|w| ax::controls(&w, area)).unwrap_or_default();
        Ok(Look { png: shot.png(width, height), width, height, title: self.title.clone(), note: None, elements: geometry::arrange(&roles::found(&nodes), area, scale(area)) })
    }

    fn act(&mut self, action: &Action) -> Result<String, Refusal> {
        if !allowed_input() {
            return Err(Refusal::new(NO_INPUT));
        }
        let mut input = Input::new();
        match action {
            Action::Click { x, y, right, double, .. } => {
                let (target, at) = self.target(*x, *y)?;
                if target.layer == 0 || ax::choose(&target, at) == Answer::Untouched {
                    focus(&target);
                    input.click(at, *right, *double, Route::Window(&target));
                }
                // What the click changes shows in the next look.
                thread::sleep(Duration::from_millis(150));
                Ok("Clicked.".to_owned())
            }
            Action::Scroll { x, y, amount } => {
                let (target, at) = self.target(*x, *y)?;
                input.scroll(at, amount.round_ties_even() as i32, Route::Window(&target));
                Ok("Scrolled.".to_owned())
            }
            Action::Type(text) => {
                let target = self.key_target()?;
                focus(&target);
                input.type_text(text, Route::Window(&target));
                Ok("Typed.".to_owned())
            }
            Action::Key(combo) => {
                let chord = keys::chord(combo, &SystemLayout)?;
                if chord.key == keys::TAB && chord.modifiers.command {
                    self.programs.next();
                    return Ok("Pressed.".to_owned());
                }
                let target = self.key_target()?;
                focus(&target);
                input.press(chord, Route::Window(&target));
                Ok("Pressed.".to_owned())
            }
        }
    }

    fn start(&mut self, launch: &Launch) -> Result<String, Refusal> {
        if !allowed_input() {
            return Err(Refusal::new(NO_INPUT));
        }
        self.programs.start(launch)
    }
}
