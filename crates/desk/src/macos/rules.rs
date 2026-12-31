//! The rules the Mac desk goes by that need no Mac: which windows may be shared, which belong
//! to an open menu, and how a share in points maps into its picture.

use crate::Refusal;
use crate::geometry::{LONGEST_EDGE, Rect};

pub const UNTITLED: &str = "Untitled window";

/// One entry of the window server's list. Bounds count in points from the top left corner of
/// the main display, as everything on the Mac desk does.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct WindowInfo {
    pub id: u32,
    pub pid: i32,
    pub layer: i32,
    pub bounds: Rect,
    pub alpha: f64,
    pub on_screen: bool,
    pub name: Option<String>,
    pub owner: Option<String>,
}

impl WindowInfo {
    /// macOS hands out window titles only with Screen Recording allowed, so the app's name
    /// stands in.
    pub fn title(&self) -> String {
        [&self.name, &self.owner].into_iter().flatten().find(|t| !t.is_empty()).cloned().unwrap_or_else(|| UNTITLED.to_owned())
    }

    /// An ordinary window of another app that shows, as the picker offers them. The Dock, the
    /// menu bar, panels that float and windows nobody can see sit on other layers or show nothing.
    pub fn is_shareable(&self, own_pid: i32) -> bool {
        self.pid != own_pid && self.layer == 0 && self.alpha > 0.0 && self.on_screen && !self.bounds.is_empty()
    }

    /// A menu, popover or sheet the shared window has open. They are windows of their own, so a
    /// picture of the shared window or a click aimed at it would miss them.
    pub fn is_popup_of(&self, shared: &WindowInfo) -> bool {
        self.pid == shared.pid && self.id != shared.id && !self.bounds.intersect(shared.bounds).is_empty() && (self.layer != shared.layer || covers(shared.bounds, self.bounds))
    }
}

/// The window of one of these programs that a click at this point reaches, from a list front to
/// back. Another program's window above it takes the click. What lies on other layers, such as
/// the Dock's window over the whole screen, lets it through.
pub fn own_at(windows: &[WindowInfo], owns: impl Fn(i32) -> bool, x: i32, y: i32) -> Option<&WindowInfo> {
    windows.iter().filter(|w| w.alpha > 0.0 && w.bounds.contains(x, y)).find(|w| owns(w.pid) || w.layer == 0).filter(|w| owns(w.pid))
}

/// Whether `inner` lies wholly inside `outer`.
pub fn covers(outer: Rect, inner: Rect) -> bool {
    inner.x >= outer.x && inner.y >= outer.y && inner.right() <= outer.right() && inner.bottom() <= outer.bottom()
}

/// Whether an accessibility window's frame is the window server's window, which accessibility
/// does not name by number.
pub fn same_frame(frame: (f64, f64, f64, f64), bounds: Rect) -> bool {
    let (x, y, width, height) = frame;
    let outer = Rect::from_edges((x - 1.0).floor() as i32, (y - 1.0).floor() as i32, (x + width + 1.0).ceil() as i32, (y + height + 1.0).ceil() as i32);
    covers(outer, bounds)
}

/// Whether the target is the frontmost window of its app at the point, which is the one
/// accessibility answers for there. The windows come front to back.
pub fn is_front_of_its_app(target: &WindowInfo, windows: &[WindowInfo], (x, y): (i32, i32)) -> bool {
    windows.iter().find(|w| w.pid == target.pid && w.alpha > 0.0 && w.bounds.contains(x, y)).is_some_and(|w| w.id == target.id)
}

/// Whether the app that had the front before a menu opened may get it back from the holder. The
/// system may have handed it the keyboard already and left the holder's window on top. In any
/// other app the person has moved on.
pub fn may_return_front(now: i32, front: i32, holder: i32) -> bool {
    now == holder || now == front
}

/// Picture pixels per point: the screen's own density, scaled down until the longest edge fits.
pub fn picture_scale(area: Rect, density: f64) -> f64 {
    density.min(LONGEST_EDGE / f64::from(area.width.max(area.height).max(1)))
}

pub fn picture_size(area: Rect, scale: f64) -> (u32, u32) {
    let side = |points: i32| (f64::from(points) * scale).round().max(1.0) as u32;
    (side(area.width), side(area.height))
}

/// A point in the picture back on the screen, refused outside the share.
pub fn to_points(area: Rect, scale: f64, x: f64, y: f64) -> Result<(i32, i32), Refusal> {
    let (x, y) = (area.x + (x / scale).round_ties_even() as i32, area.y + (y / scale).round_ties_even() as i32);
    if !area.contains(x, y) {
        return Err(Refusal::new("The point lies outside the share."));
    }
    Ok((x, y))
}

/// Refuses a point on one of the app's own windows. The pinboard lies over the whole share, so
/// a click there would only set a pin, and the person hears why.
pub fn clear_of(own: &[Rect], area: Rect, x: i32, y: i32) -> Result<(), Refusal> {
    match own.iter().find(|r| r.contains(x, y)) {
        Some(r) if covers(*r, area) => Err(Refusal::new("The person at the Mac has the pinboard open over the share, so clicks and scrolls would land on it. Try again once it is closed.")),
        Some(_) => Err(Refusal::new("That point lies on KnightSight itself.")),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn window(id: u32, pid: i32, layer: i32, bounds: Rect) -> WindowInfo {
        WindowInfo { id, pid, layer, bounds, alpha: 1.0, on_screen: true, ..WindowInfo::default() }
    }

    #[test]
    fn a_window_without_a_title_goes_by_its_app() {
        let mut w = window(1, 10, 0, Rect::new(0, 0, 100, 100));
        assert_eq!(w.title(), UNTITLED);
        w.owner = Some("Notes".into());
        assert_eq!(w.title(), "Notes");
        w.name = Some(String::new());
        assert_eq!(w.title(), "Notes");
        w.name = Some("Shopping".into());
        assert_eq!(w.title(), "Shopping");
    }

    #[test]
    fn only_shown_ordinary_windows_of_other_apps_may_be_shared() {
        let ordinary = window(1, 10, 0, Rect::new(0, 0, 400, 300));
        assert!(ordinary.is_shareable(99));
        assert!(!ordinary.is_shareable(10), "KnightSight's own window");
        assert!(!window(2, 10, 20, Rect::new(0, 0, 1440, 900)).is_shareable(99), "the Dock");
        assert!(!window(3, 10, 25, Rect::new(0, 0, 1440, 24)).is_shareable(99), "the menu bar");
        assert!(!WindowInfo { alpha: 0.0, ..ordinary.clone() }.is_shareable(99), "a window that shows nothing");
        assert!(!WindowInfo { on_screen: false, ..ordinary.clone() }.is_shareable(99), "a minimized window");
        assert!(!WindowInfo { bounds: Rect::new(0, 0, 0, 30), ..ordinary }.is_shareable(99), "a window without size");
    }

    #[test]
    fn a_click_reaches_the_programs_window_unless_another_covers_it() {
        let screen = Rect::new(0, 0, 1280, 800);
        let own = [window(1, 10, 101, Rect::new(100, 100, 50, 50)), window(2, 10, 0, Rect::new(0, 0, 400, 300))];
        let at = |windows: &[WindowInfo], x, y| own_at(windows, |pid| pid == 10, x, y).map(|w| w.id);
        assert_eq!(at(&own, 120, 120), Some(1), "the menu above the window");
        assert_eq!(at(&own, 10, 10), Some(2));
        assert_eq!(at(&own, 500, 10), None, "the empty desk");
        let above = |layer| [window(3, 11, layer, screen), own[1].clone()];
        assert_eq!(at(&above(0), 10, 10), None, "another program's window above");
        assert_eq!(at(&above(20), 10, 10), Some(2), "the Dock's, which lets clicks through");
    }

    #[test]
    fn a_menu_of_the_shared_window_counts_as_its_popup() {
        let shared = window(1, 10, 0, Rect::new(100, 100, 600, 400));
        assert!(window(2, 10, 101, Rect::new(150, 120, 200, 300)).is_popup_of(&shared), "a menu on its own layer");
        assert!(window(3, 10, 0, Rect::new(200, 130, 300, 200)).is_popup_of(&shared), "a sheet inside the window");
        assert!(window(4, 10, 101, Rect::new(650, 450, 200, 300)).is_popup_of(&shared), "a menu reaching past the edge");
        assert!(!window(5, 10, 0, Rect::new(500, 300, 600, 400)).is_popup_of(&shared), "another window of the app");
        assert!(!window(6, 11, 101, Rect::new(150, 120, 200, 300)).is_popup_of(&shared), "a menu of another app");
        assert!(!window(7, 10, 101, Rect::new(900, 600, 50, 50)).is_popup_of(&shared), "a menu elsewhere");
        assert!(!shared.is_popup_of(&shared));
    }

    #[test]
    fn only_windows_of_the_same_app_hide_a_control_from_accessibility() {
        let shared = window(1, 10, 0, Rect::new(100, 100, 600, 400));
        let other_app = window(2, 11, 0, Rect::new(0, 0, 1440, 900));
        let twin = window(3, 10, 0, shared.bounds);
        let unseen = WindowInfo { alpha: 0.0, ..twin.clone() };
        let at = (150, 150);
        assert!(is_front_of_its_app(&shared, &[other_app, shared.clone(), twin.clone()], at));
        assert!(!is_front_of_its_app(&shared, &[twin.clone(), shared.clone()], at));
        assert!(is_front_of_its_app(&shared, &[unseen, shared.clone()], at));
        assert!(is_front_of_its_app(&shared, &[window(4, 10, 0, Rect::new(600, 400, 300, 300)), shared.clone()], at));
        assert!(!is_front_of_its_app(&shared, &[twin], at));
    }

    #[test]
    fn the_front_goes_back_only_while_the_person_has_not_moved_on() {
        let (editor, shared, mail) = (10, 20, 30);
        assert!(may_return_front(shared, editor, shared), "the app with the menu still has it");
        assert!(may_return_front(editor, editor, shared), "the keyboard is back, the window may still lie behind");
        assert!(!may_return_front(mail, editor, shared), "a third app");
    }

    #[test]
    fn an_accessibility_frame_matches_within_a_point() {
        let bounds = Rect::new(100, 50, 640, 480);
        assert!(same_frame((100.0, 50.0, 640.0, 480.0), bounds));
        assert!(same_frame((100.4, 50.5, 639.5, 479.0), bounds));
        assert!(!same_frame((120.0, 50.0, 640.0, 480.0), bounds));
    }

    #[test]
    fn a_retina_share_keeps_its_pixels_until_the_longest_edge_fits() {
        assert_eq!(picture_scale(Rect::new(0, 0, 784, 600), 2.0), 2.0);
        assert_eq!(picture_size(Rect::new(0, 0, 784, 600), 2.0), (1568, 1200));
        assert_eq!(picture_scale(Rect::new(0, 0, 1568, 900), 2.0), 1.0);
        assert_eq!(picture_scale(Rect::new(0, 0, 3136, 900), 1.0), 0.5);
        assert_eq!(picture_size(Rect::new(0, 0, 3136, 1), 0.5), (1568, 1));
    }

    #[test]
    fn a_picture_point_maps_back_to_screen_points() {
        let area = Rect::new(100, 200, 784, 600);
        assert_eq!(to_points(area, 2.0, 60.0, 40.0), Ok((130, 220)));
        assert_eq!(to_points(area, 2.0, 1567.0, 1199.0), Err(Refusal::new("The point lies outside the share.")));
        assert_eq!(to_points(area, 2.0, 1566.0, 1198.0), Ok((883, 799)));
        assert_eq!(to_points(area, 2.0, -4.0, 10.0), Err(Refusal::new("The point lies outside the share.")));
    }

    #[test]
    fn a_click_on_the_pinboard_is_refused_with_the_reason() {
        let area = Rect::new(100, 100, 400, 300);
        assert_eq!(clear_of(&[], area, 150, 150), Ok(()));
        assert_eq!(clear_of(&[Rect::new(100, 100, 400, 300)], area, 150, 150).unwrap_err().message, "The person at the Mac has the pinboard open over the share, so clicks and scrolls would land on it. Try again once it is closed.");
        assert_eq!(clear_of(&[Rect::new(140, 140, 30, 30)], area, 150, 150), Err(Refusal::new("That point lies on KnightSight itself.")));
        assert_eq!(clear_of(&[Rect::new(140, 140, 30, 30)], area, 300, 300), Ok(()));
    }
}
