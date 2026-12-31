//! The desk on an X11 session: a top-level window or a region of the screen, pictured through
//! Composite and driven by XTEST, which needs the window in front for a moment.

mod capture;
mod display;
mod input;

use std::thread;
use std::time::{Duration, Instant};

use x11rb::NONE;
use x11rb::protocol::xproto::{ConnectionExt as _, Window as Xid};

use self::display::{UNTITLED, x};
use self::input::Input;
use crate::geometry::{self, Found, Rect};
use crate::marking::{Marking, Part};
use crate::{Action, Desk, Look, Overlay, Refusal, Shot, atspi, keysym};

const LEFT: u8 = 1;
const RIGHT: u8 = 3;
const WHEEL_UP: u8 = 4;
const WHEEL_DOWN: u8 = 5;

/// A window the person may pick to share.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Window {
    pub handle: isize,
    pub title: String,
    pub class: String,
    pub pid: u32,
    pub bounds: Rect,
}

/// The windows on the desktop that can be shared, topmost first: visible, titled application
/// windows of other programs.
pub fn open_windows() -> Vec<Window> {
    let Ok(x) = x() else { return Vec::new() };
    x.clients()
        .into_iter()
        .filter(|&w| !x.is_own(w) && !x.is_desktop(w) && !x.is_minimized(w))
        .filter_map(|w| {
            let title = x.title(w);
            let bounds = x.bounds(w).filter(|b| !b.is_empty())?;
            (title != UNTITLED).then(|| Window { handle: w as isize, title, class: x.class(w), pid: x.pid(w).unwrap_or_default(), bounds })
        })
        .collect()
}

/// The first top-level window of another process whose title and class pass `wanted`.
pub fn find_window(wanted: impl Fn(&str, &str) -> bool) -> Option<isize> {
    let x = x().ok()?;
    x.clients().into_iter().find(|&w| !x.is_own(w) && wanted(&x.title(w), &x.class(w))).map(|w| w as isize)
}

/// Brings a top-level window to the front.
pub fn raise(handle: isize) {
    if let Ok(x) = x() {
        x.activate(handle as Xid);
    }
}

/// The window a click at this screen point picks, if it may be shared.
pub fn window_at(px: i32, py: i32) -> Option<isize> {
    let x = x().ok()?;
    let w = x.at(px, py)?;
    (!x.is_own(w) && !x.is_desktop(w)).then_some(w as isize)
}

/// The child of the root that holds a window, which is what the stacking order knows about: the
/// window manager's frame around it, or the window itself.
pub fn top_level(handle: isize) -> isize {
    x().map_or(handle, |x| x.top(handle as Xid) as isize)
}

/// The screens, in screen pixels. A whole screen is shared as a region of exactly its size.
pub fn screens() -> Vec<Rect> {
    x().map(|x| x.screens()).unwrap_or_default()
}

enum Shared {
    Window { id: Xid, owner: Option<(u32, Option<u64>)> },
    /// A region has no window of its own. `focus` is the window that took the last click inside
    /// it, and keys only go there.
    Region { area: Rect, title: String, focus: Option<Xid> },
    /// A display with nobody at it. There is no one to give the front or the pointer back to,
    /// so both stay where the input left them and keys go to the window in front.
    Alone { title: String },
}

pub struct X11Desk {
    shared: Shared,
    /// The last click from the share's top left corner, where the pointer waits while it types.
    clicked: Option<(i32, i32)>,
    /// The window that was in front before an opened menu kept the share there, which gets the
    /// front back once the menu has closed.
    lent: Option<Xid>,
    /// The frame kept drawing by [`X11Desk::keep_drawing`].
    drawing: Option<Xid>,
    overlay: Box<dyn Overlay>,
}

impl X11Desk {
    pub fn window(handle: isize, overlay: impl Overlay + 'static) -> Self {
        let id = handle as Xid;
        let owner = x().ok().and_then(|x| x.owner(id));
        Self::sharing(Shared::Window { id, owner }, overlay)
    }

    /// A region of the screen, or a whole screen from [`screens`].
    pub fn region(area: Rect, title: impl Into<String>, overlay: impl Overlay + 'static) -> Self {
        Self::sharing(Shared::Region { area, title: title.into(), focus: None }, overlay)
    }

    /// The whole of a display that nobody else works on.
    pub fn alone(title: impl Into<String>) -> Self {
        Self::sharing(Shared::Alone { title: title.into() }, ())
    }

    fn sharing(shared: Shared, overlay: impl Overlay + 'static) -> Self {
        X11Desk { shared, clicked: None, lent: None, drawing: None, overlay: Box::new(overlay) }
    }

    fn id(&self) -> Option<Xid> {
        match self.shared {
            Shared::Window { id, .. } => Some(id),
            Shared::Region { .. } | Shared::Alone { .. } => None,
        }
    }

    /// Keeps a shared window drawing into a picture of its own for as long as this desk lives,
    /// so a look sees it while other windows cover it.
    pub fn keep_drawing(&mut self) {
        if let (Some(id), Ok(x), None) = (self.id(), x(), self.drawing) {
            self.drawing = Some(capture::keep_drawing(x, id));
        }
    }

    /// Whether the shared window has closed, even when its id has gone on to another one.
    pub fn is_gone(&self) -> bool {
        match self.shared {
            Shared::Window { id, owner } => x().is_ok_and(|x| !x.exists(id) || x.owner(id) != owner),
            Shared::Region { .. } | Shared::Alone { .. } => false,
        }
    }

    /// Whether the shared window shows nothing right now, so the app can hide its marks.
    pub fn is_hidden(&self) -> bool {
        self.id().is_some_and(|id| x().is_ok_and(|x| x.is_minimized(id)))
    }

    /// The share's place on the screen.
    pub fn area(&self) -> Rect {
        match &self.shared {
            Shared::Window { id, .. } => x().ok().and_then(|x| x.bounds(*id)).unwrap_or_default(),
            Shared::Region { area, .. } => *area,
            Shared::Alone { .. } => screens().first().copied().unwrap_or_default(),
        }
    }

    /// The share at its full size, without the app's own windows on it.
    pub fn shot(&self) -> Result<Shot, Refusal> {
        self.ready()?;
        self.picture()
    }

    /// How many of the share's pixels make one unit of the pinboard: the screen's DPI over 96.
    pub fn density(&self) -> f32 {
        x().ok().and_then(|x| x.dpi()).map_or(1.0, |dpi| dpi / 96.0)
    }

    pub fn title(&self) -> String {
        match &self.shared {
            Shared::Window { id, .. } => x().map(|x| x.title(*id)).unwrap_or_default(),
            Shared::Region { title, .. } | Shared::Alone { title } => title.clone(),
        }
    }

    fn ready(&self) -> Result<(), Refusal> {
        let x = x()?;
        let Some(id) = self.id() else { return Ok(()) };
        if self.is_gone() {
            return Err(Refusal::new("The shared window has closed, so the share has ended."));
        }
        if x.is_minimized(id) && !unminimize(id) {
            return Err(Refusal::new("The shared window is minimized and did not come back."));
        }
        Ok(())
    }

    fn picture(&self) -> Result<Shot, Refusal> {
        let x = x()?;
        if let Shared::Window { id, .. } = self.shared {
            return capture::window(x, id);
        }
        let area = self.area();
        if !self.overlay.lies_over(area) {
            return capture::screen(x, area);
        }
        self.overlay.step_aside();
        thread::sleep(Duration::from_millis(40));
        let shot = capture::screen(x, area);
        self.overlay.step_back();
        shot
    }

    /// The window whose accessibility tree belongs to the share: the shared one, the one under
    /// the middle of a region, or the one in front. With its place, its process and its title,
    /// if it has one.
    fn read_window(&self, area: Rect) -> Option<(Rect, Option<u32>, Option<String>)> {
        let x = x().ok()?;
        let id = match self.shared {
            Shared::Window { id, .. } => id,
            Shared::Region { .. } => x.at(area.x + area.width / 2, area.y + area.height / 2).filter(|&w| !x.is_own(w))?,
            Shared::Alone { .. } => x.front(),
        };
        Some((x.bounds(id)?, x.pid(id), Some(x.title(id)).filter(|t| t != UNTITLED)))
    }

    /// The controls of the share's window in screen pixels.
    fn controls(&self, area: Rect) -> Option<Vec<Found>> {
        let (window, pid, title) = self.read_window(area)?;
        let controls = atspi::read(pid, title.as_deref(), (window.width, window.height))?;
        Some(controls.found.into_iter().map(|f| Found { bounds: moved(f.bounds, window), ..f }).collect())
    }

    // XTEST input lands on whatever shows at the point, over a shared window as much as in a
    // region, so a point on one of the app's own windows is refused for both.
    fn root_for(&mut self, px: i32, py: i32) -> Result<Xid, Refusal> {
        geometry::clear_of(&self.overlay.own_areas(), px, py)?;
        if let Some(id) = self.id() {
            return Ok(id);
        }
        let x = x()?;
        let w = x.at(px, py).filter(|&w| !x.is_own(w)).ok_or_else(|| Refusal::new("No window that takes input lies at this point."))?;
        // Keys go on to the window the menu belongs to, which keeps the focus.
        if let Shared::Region { focus, .. } = &mut self.shared
            && !x.is_popup(w)
        {
            *focus = Some(w);
        }
        Ok(w)
    }

    fn key_root(&self) -> Result<Xid, Refusal> {
        match self.shared {
            Shared::Window { id, .. } => Ok(id),
            Shared::Region { focus, .. } => focus
                .filter(|&f| x().is_ok_and(|x| x.exists(f)))
                .ok_or_else(|| Refusal::new("Keys go to the window last clicked inside the region, and nothing has been clicked there yet.")),
            Shared::Alone { .. } => match x()?.front() {
                NONE => Err(Refusal::new("No window is open on the own desk yet. Start a program first.")),
                front => Ok(front),
            },
        }
    }

    /// Waits for a pause in the person's own input, brings the window to the front for a
    /// moment and then gives the front and the pointer back. A menu that just opened would
    /// close as the focus leaves, so the window keeps the front until it has closed. Returns how
    /// the reply to the assistant goes on.
    fn foreground(&mut self, w: Xid, input: &mut Input, act: impl FnOnce(&mut Input) -> Result<(), Refusal>) -> Result<String, Refusal> {
        let x = x()?;
        if let Shared::Alone { .. } = self.shared {
            act(input)?;
            x.sync();
            thread::sleep(Duration::from_millis(50));
            return Ok(".".to_owned());
        }
        let give_up = Instant::now() + Duration::from_secs(8);
        while x.idle().is_some_and(|idle| idle < Duration::from_millis(1200)) {
            if Instant::now() > give_up {
                return Err(Refusal::new("This window needs the foreground for a moment, but the mouse or keyboard is in use."));
            }
            thread::sleep(Duration::from_millis(100));
        }
        let (cx, cy) = x.pointer();
        if x.is_popup(w) {
            return self.on_popup(w, input, (cx, cy), act);
        }
        let front = self.lent.unwrap_or_else(|| x.front());
        self.overlay.step_aside();
        if !x.activate(w) {
            self.overlay.step_back();
            return Err(Refusal::new("The shared window cannot be brought to the front."));
        }
        let done = act(input).and_then(|()| {
            x.sync();
            thread::sleep(Duration::from_millis(150));
            if x.exists(w) { Ok(()) } else { Err(Refusal::new("The window closed while the input went to it.")) }
        });
        input.move_to(cx, cy);
        self.overlay.step_back();
        done?;
        if !x.popups(w).is_empty() {
            self.lent = Some(front);
            return Ok(", briefly in the foreground. A menu is open, so the window stays in front until it closes.".to_owned());
        }
        self.lent = None;
        if front != w {
            x.activate(front);
        }
        Ok(", briefly in the foreground.".to_owned())
    }

    /// A menu shows over the window that opened it, which keeps the front while the click goes
    /// in. Once the menu has closed, the window in front before it gets the front back.
    fn on_popup(&mut self, w: Xid, input: &mut Input, pointer: (i32, i32), act: impl FnOnce(&mut Input) -> Result<(), Refusal>) -> Result<String, Refusal> {
        let x = x()?;
        self.overlay.step_aside();
        let done = act(input).map(|()| {
            x.sync();
            thread::sleep(Duration::from_millis(150));
        });
        input.move_to(pointer.0, pointer.1);
        self.overlay.step_back();
        done?;
        if !x.is_mapped(w)
            && let Some(front) = self.lent.take()
        {
            x.activate(front);
        }
        Ok(", briefly in the foreground.".to_owned())
    }

    fn click(&mut self, input: &mut Input, px: f64, py: f64, right: bool, double: bool) -> Result<String, Refusal> {
        let area = self.area();
        let (px, py) = geometry::to_screen(area, px, py)?;
        let w = self.root_for(px, py)?;
        let spot = (px - area.x, py - area.y);
        self.clicked = Some(spot);
        let clicks = if double { 2 } else { 1 };
        self.overlay.aim(spot, clicks);
        let how = self.foreground(w, input, |input| {
            input.move_to(px, py);
            input.click(if right { RIGHT } else { LEFT }, clicks);
            Ok(())
        })?;
        Ok(format!("Clicked{how}"))
    }

    fn scroll(&mut self, input: &mut Input, px: f64, py: f64, amount: f64) -> Result<String, Refusal> {
        let area = self.area();
        let (px, py) = geometry::to_screen(area, px, py)?;
        let w = self.root_for(px, py)?;
        let notches = amount.round_ties_even() as i32;
        self.overlay.aim((px - area.x, py - area.y), 0);
        let how = self.foreground(w, input, |input| {
            input.move_to(px, py);
            input.click(if notches > 0 { WHEEL_DOWN } else { WHEEL_UP }, notches.unsigned_abs());
            Ok(())
        })?;
        Ok(format!("Scrolled{how}"))
    }

    fn aim_at_keys(&self) {
        let area = self.area();
        self.overlay.aim(self.clicked.unwrap_or((area.width / 2, area.height / 2)), 0);
    }

    fn type_text(&mut self, input: &mut Input, text: &str) -> Result<String, Refusal> {
        let w = self.key_root()?;
        self.aim_at_keys();
        let how = self.foreground(w, input, |input| input.type_text(text))?;
        Ok(format!("Typed{how}"))
    }

    fn press(&mut self, input: &mut Input, keys: &str) -> Result<String, Refusal> {
        let w = self.key_root()?;
        let chord = keysym::chord(keys)?;
        self.overlay.keep();
        let how = self.foreground(w, input, |input| input.press(&chord))?;
        Ok(format!("Pressed{how}"))
    }
}

impl Marking for X11Desk {
    fn parts(&self) -> Option<Vec<Part>> {
        let (window, pid, title) = self.read_window(self.area())?;
        let parts = atspi::parts(pid, title.as_deref(), (window.width, window.height))?;
        Some(parts.into_iter().map(|p| Part { bounds: moved(p.bounds, window), ..p }).collect())
    }
}

/// A box in a window's own coordinates, on the screen.
fn moved(r: Rect, window: Rect) -> Rect {
    Rect { x: r.x + window.x, y: r.y + window.y, ..r }
}

impl Drop for X11Desk {
    fn drop(&mut self) {
        if let (Some(top), Ok(x)) = (self.drawing, x()) {
            capture::stop_drawing(x, top);
        }
    }
}

/// A minimized window draws nothing. Mapping it again brings it back, and a restack request
/// puts it below the others, behind whatever the person works in.
fn unminimize(w: Xid) -> bool {
    let Ok(x) = x() else { return false };
    let front = x.front();
    let _ = x.conn.map_window(w);
    x.send_root(w, "_NET_RESTACK_WINDOW", [2, 0, 1, 0, 0]);
    for _ in 0..40 {
        if !x.is_minimized(w) {
            break;
        }
        thread::sleep(Duration::from_millis(25));
    }
    x.send_root(w, "_NET_RESTACK_WINDOW", [2, 0, 1, 0, 0]);
    // Window managers that focus a window as it maps get the old one handed back.
    if front != 0 && front != w {
        x.send_root(front, "_NET_ACTIVE_WINDOW", [2, 0, 0, 0, 0]);
    }
    if x.is_minimized(w) {
        return false;
    }
    thread::sleep(Duration::from_millis(300));
    true
}

impl Desk for X11Desk {
    fn look(&mut self) -> Result<Look, Refusal> {
        self.ready()?;
        let shot = self.picture()?;
        let (width, height) = geometry::picture_size(shot.width as i32, shot.height as i32);
        let area = self.area();
        let elements = self.controls(area).map(|found| geometry::arrange(&found, area, geometry::scale(area.width, area.height))).unwrap_or_default();
        Ok(Look { png: shot.png(width, height), width, height, title: self.title(), note: None, elements })
    }

    fn act(&mut self, action: &Action) -> Result<String, Refusal> {
        self.ready()?;
        let mut input = Input::new(x()?);
        let done = match action {
            Action::Click { x, y, right, double, .. } => self.click(&mut input, *x, *y, *right, *double),
            Action::Scroll { x, y, amount } => self.scroll(&mut input, *x, *y, *amount),
            Action::Type(text) => self.type_text(&mut input, text),
            Action::Key(keys) => self.press(&mut input, keys),
        };
        done.map_err(|refusal| Refusal { delivered: input.sent, ..refusal })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Panel;

    impl Overlay for Panel {
        fn own_areas(&self) -> Vec<Rect> {
            vec![Rect::new(100, 100, 200, 100)]
        }
    }

    fn region() -> X11Desk {
        X11Desk::region(Rect::new(0, 0, 800, 600), "Region 800 x 600", Panel)
    }

    #[test]
    fn a_region_keeps_the_title_and_area_it_was_given() {
        let desk = region();
        assert_eq!((desk.title().as_str(), desk.area()), ("Region 800 x 600", Rect::new(0, 0, 800, 600)));
        assert!(!desk.is_gone());
        assert!(!desk.is_hidden());
    }

    #[test]
    fn keys_in_a_region_wait_for_a_click_there() {
        let refused = Err(Refusal::new("Keys go to the window last clicked inside the region, and nothing has been clicked there yet."));
        assert_eq!(region().key_root(), refused);
    }

    #[test]
    fn a_point_on_the_apps_own_window_in_a_region_is_refused() {
        assert_eq!(region().root_for(150, 150), Err(Refusal::new("That point lies on KnightSight itself.")));
    }
}
