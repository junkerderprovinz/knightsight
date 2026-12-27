//! The pickers' reading of the pointer: which window or screen lies under it, and the rectangle
//! a drag spans. Everything counts in screen pixels.

use crate::Rect;

/// A region smaller than this on either side is taken for a slip of the hand.
const SMALLEST: i32 = 20;

/// The first of the areas, topmost first, that holds the point.
pub fn under(areas: &[Rect], (x, y): (i32, i32)) -> Option<usize> {
    areas.iter().position(|a| a.contains(x, y))
}

/// The rectangle dragged across the screens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Drag {
    start: Option<(i32, i32)>,
    pub selection: Rect,
}

impl Drag {
    pub fn press(&mut self, at: (i32, i32)) {
        self.start = Some(at);
        self.selection = Rect::default();
    }

    /// Whether the button went down on the picker, so its release ends the drag.
    pub fn is_active(&self) -> bool {
        self.start.is_some()
    }

    /// Whether the selection changed.
    pub fn move_to(&mut self, (x, y): (i32, i32)) -> bool {
        let Some((sx, sy)) = self.start else { return false };
        let selection = Rect::from_edges(sx.min(x), sy.min(y), sx.max(x), sy.max(y));
        let changed = selection != self.selection;
        self.selection = selection;
        changed
    }

    /// The region picked, or `None` for one too small to mean anything.
    pub fn release(&mut self, at: (i32, i32)) -> Option<Rect> {
        self.move_to(at);
        self.start = None;
        let r = self.selection;
        (r.width >= SMALLEST && r.height >= SMALLEST).then_some(r)
    }
}

/// The screen around a hole cut out of it, as four strips: above and below span the screen, the
/// sides fit between them. Strips without room come out empty.
#[cfg(any(target_os = "macos", test))]
pub fn around(screen: Rect, hole: Rect) -> [Rect; 4] {
    let hole = hole.intersect(screen);
    if hole.is_empty() {
        return [screen, Rect::default(), Rect::default(), Rect::default()];
    }
    [
        Rect::from_edges(screen.x, screen.y, screen.right(), hole.y),
        Rect::from_edges(screen.x, hole.bottom(), screen.right(), screen.bottom()),
        Rect::from_edges(screen.x, hole.y, hole.x, hole.bottom()),
        Rect::from_edges(hole.right(), hole.y, screen.right(), hole.bottom()),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_topmost_window_under_the_pointer_lights_up() {
        let windows = [Rect::new(100, 100, 200, 200), Rect::new(0, 0, 800, 600)];
        assert_eq!(under(&windows, (150, 150)), Some(0));
        assert_eq!(under(&windows, (50, 50)), Some(1));
        assert_eq!(under(&windows, (900, 50)), None);
    }

    #[test]
    fn a_screen_left_of_the_main_one_is_found_by_its_negative_pixels() {
        let screens = [Rect::new(0, 0, 2560, 1440), Rect::new(-1920, 200, 1920, 1080)];
        assert_eq!(under(&screens, (-10, 500)), Some(1));
        assert_eq!(under(&screens, (-10, 100)), None);
    }

    #[test]
    fn a_drag_in_any_direction_spans_the_same_rectangle() {
        let mut drag = Drag::default();
        drag.press((300, 200));
        assert!(drag.is_active());
        assert!(drag.move_to((100, 400)));
        assert_eq!(drag.selection, Rect::new(100, 200, 200, 200));
        assert_eq!(drag.release((100, 400)), Some(Rect::new(100, 200, 200, 200)));
    }

    #[test]
    fn a_drag_across_two_screens_keeps_both_parts() {
        let mut drag = Drag::default();
        drag.press((-500, 300));
        assert_eq!(drag.release((400, 700)), Some(Rect::new(-500, 300, 900, 400)));
    }

    #[test]
    fn a_tiny_drag_picks_nothing() {
        let mut drag = Drag::default();
        drag.press((10, 10));
        assert_eq!(drag.release((40, 25)), None);
    }

    #[test]
    fn the_screen_around_a_selection_is_four_strips() {
        let screen = Rect::new(0, 0, 1000, 800);
        let strips = around(screen, Rect::new(100, 200, 300, 400));
        assert_eq!(strips, [Rect::new(0, 0, 1000, 200), Rect::new(0, 600, 1000, 200), Rect::new(0, 200, 100, 400), Rect::new(400, 200, 600, 400)]);
    }

    #[test]
    fn a_selection_on_another_screen_leaves_this_one_whole() {
        let screen = Rect::new(-1920, 0, 1920, 1080);
        assert_eq!(around(screen, Rect::new(100, 100, 300, 300))[0], screen);
        assert!(around(screen, Rect::new(100, 100, 300, 300))[1..].iter().all(Rect::is_empty));
    }

    #[test]
    fn moving_before_a_press_changes_nothing() {
        let mut drag = Drag::default();
        assert!(!drag.is_active());
        assert!(!drag.move_to((40, 40)));
        assert_eq!(drag.selection, Rect::default());
    }
}
