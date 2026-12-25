//! Where marks lie. A window's notes count in its pixels at 96 DPI from its top left corner, so
//! they stay on their spot when the window moves and grow along on a denser screen. A region
//! has a density of one.

use crate::colour::{ACCENT, AREA, INK, PIN, Rgb};
use crate::{Bounds, Mark, Rect};

/// The most marks one note holds, one letter each.
pub const MOST_MARKS: usize = 26;

pub fn to_share((x, y): (i32, i32), area: Rect, density: f32) -> (f32, f32) {
    ((x - area.x) as f32 / density, (y - area.y) as f32 / density)
}

pub fn in_share(screen: Rect, area: Rect, density: f32) -> Bounds {
    let (x, y) = to_share((screen.x, screen.y), area, density);
    Bounds { x, y, width: screen.width as f32 / density, height: screen.height as f32 / density }
}

pub fn to_screen(b: Bounds, area: Rect, density: f32) -> Rect {
    let round = |v: f32| v.round() as i32;
    Rect::new(round(area.x as f32 + b.x * density), round(area.y as f32 + b.y * density), round(b.width * density), round(b.height * density))
}

impl Mark {
    /// The box a mark covers. A pin's has no size, a drawing's wraps its strokes and their width.
    pub fn bounds(&self) -> Bounds {
        match self {
            Mark::Pin { x, y } => Bounds { x: *x, y: *y, width: 0.0, height: 0.0 },
            Mark::Area(b) | Mark::Element(b, _) => *b,
            Mark::Drawing(strokes) => {
                let points = strokes.iter().flat_map(|s| s.points.iter());
                let Some(reach) = strokes.iter().filter(|s| !s.points.is_empty()).map(|s| s.width / 2.0).reduce(f32::max) else {
                    return Bounds::default();
                };
                let (mut left, mut top, mut right, mut bottom) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
                for &(x, y) in points {
                    (left, top, right, bottom) = (left.min(x), top.min(y), right.max(x), bottom.max(y));
                }
                Bounds { x: left - reach, y: top - reach, width: right - left + 2.0 * reach, height: bottom - top + 2.0 * reach }
            }
        }
    }

    pub fn is_pin(&self) -> bool {
        matches!(self, Mark::Pin { .. })
    }

    pub fn colour(&self) -> Rgb {
        match self {
            Mark::Pin { .. } => PIN,
            Mark::Area(_) => AREA,
            Mark::Element(..) => ACCENT,
            Mark::Drawing(_) => INK,
        }
    }

    /// Whether any of it lies on the share. A window that shrank can leave a mark outside of it,
    /// which then waits there unseen, and a drawing whose strokes were all taken back has no
    /// place at all.
    pub fn shows(&self, area: Rect, density: f32) -> bool {
        let r = to_screen(self.bounds(), area, density);
        match self {
            Mark::Pin { .. } => area.contains(r.x, r.y),
            Mark::Drawing(strokes) if strokes.iter().all(|s| s.points.is_empty()) => false,
            _ => !r.intersect(area).is_empty(),
        }
    }
}

/// The marks of one note tell apart by a letter, 3a and 3b.
pub fn label(number: u32, mark: usize, count: usize) -> String {
    if count == 1 { number.to_string() } else { format!("{number}{}", char::from(b'a' + mark as u8)) }
}

/// Whether a click picks a mark drawn in `r`: its badge, or its box too unless that is left free
/// for marking the elements inside it.
pub fn hits(r: Rect, (x, y): (i32, i32), k: f32, boxes: bool) -> bool {
    let pin = r.width == 0 && r.height == 0;
    let reach = if pin { 14.0 } else { 13.0 } * k;
    let (dx, dy) = ((x - r.x) as f32, (y - r.y) as f32);
    if dx * dx + dy * dy <= reach * reach {
        return true;
    }
    let grow = (3.0 * k) as i32;
    boxes && !pin && Rect::new(r.x - grow, r.y - grow, r.width + 2 * grow, r.height + 2 * grow).contains(x, y)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Stroke;

    const WINDOW: Rect = Rect { x: 1000, y: 200, width: 800, height: 600 };

    fn stroke(width: f32, points: &[(f32, f32)]) -> Stroke {
        Stroke { width, points: points.to_vec() }
    }

    #[test]
    fn a_mark_keeps_its_spot_when_the_window_moves_to_a_denser_screen() {
        let mark = Bounds { x: 10.0, y: 20.0, width: 100.0, height: 50.0 };
        assert_eq!(to_screen(mark, WINDOW, 1.0), Rect::new(1010, 220, 100, 50));
        assert_eq!(to_screen(mark, Rect::new(-3000, 0, 1600, 1200), 2.0), Rect::new(-2980, 40, 200, 100));
    }

    #[test]
    fn screen_pixels_turn_into_share_units_and_back() {
        let density = 1.5;
        let b = in_share(Rect::new(1150, 350, 300, 150), WINDOW, density);
        assert_eq!(b, Bounds { x: 100.0, y: 100.0, width: 200.0, height: 100.0 });
        assert_eq!(to_screen(b, WINDOW, density), Rect::new(1150, 350, 300, 150));
        assert_eq!(to_share((1003, 206), WINDOW, density), (2.0, 4.0));
    }

    #[test]
    fn a_drawing_wraps_its_strokes_and_their_width() {
        let drawing = Mark::Drawing(vec![stroke(4.0, &[(10.0, 10.0), (50.0, 30.0)]), stroke(10.0, &[(20.0, 40.0)])]);
        assert_eq!(drawing.bounds(), Bounds { x: 5.0, y: 5.0, width: 50.0, height: 40.0 });
        assert_eq!(Mark::Drawing(Vec::new()).bounds(), Bounds::default());
    }

    #[test]
    fn a_mark_left_outside_a_shrunken_window_waits_unseen() {
        let area = Mark::Area(Bounds { x: 900.0, y: 10.0, width: 50.0, height: 50.0 });
        assert!(!area.shows(WINDOW, 1.0));
        assert!(area.shows(Rect::new(1000, 200, 1000, 600), 1.0));
        assert!(Mark::Pin { x: 799.0, y: 0.0 }.shows(WINDOW, 1.0));
        assert!(!Mark::Pin { x: 800.0, y: 0.0 }.shows(WINDOW, 1.0));
    }

    #[test]
    fn a_drawing_with_every_stroke_taken_back_shows_nowhere() {
        assert!(!Mark::Drawing(Vec::new()).shows(WINDOW, 1.0));
        assert!(Mark::Drawing(vec![stroke(5.0, &[(10.0, 10.0)])]).shows(WINDOW, 1.0));
    }

    #[test]
    fn the_marks_of_one_note_tell_apart_by_a_letter() {
        assert_eq!(label(3, 0, 1), "3");
        assert_eq!(label(3, 0, 2), "3a");
        assert_eq!(label(12, 1, 2), "12b");
        assert_eq!(label(1, 25, 26), "1z");
    }

    #[test]
    fn a_click_on_the_badge_picks_a_mark() {
        let r = Rect::new(100, 100, 200, 100);
        assert!(hits(r, (110, 105), 1.0, false));
        assert!(!hits(r, (200, 150), 1.0, false));
    }

    #[test]
    fn a_click_inside_the_box_picks_it_only_where_boxes_count() {
        let r = Rect::new(100, 100, 200, 100);
        assert!(hits(r, (200, 150), 1.0, true));
        assert!(hits(r, (302, 150), 1.0, true));
        assert!(!hits(r, (310, 150), 1.0, true));
    }

    #[test]
    fn a_pin_is_picked_on_its_badge_alone() {
        let pin = Rect::new(100, 100, 0, 0);
        assert!(hits(pin, (110, 108), 1.0, true));
        assert!(!hits(pin, (115, 110), 1.0, true));
    }

    #[test]
    fn badges_grow_with_the_screen_scale() {
        assert!(hits(Rect::new(100, 100, 0, 0), (120, 110), 2.0, false));
    }
}
