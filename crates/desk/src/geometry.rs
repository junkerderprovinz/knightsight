//! Coordinate maths every desk shares. A look's picture is scaled down to a longest edge, and
//! the assistant points into that picture, never at the screen.

use crate::{Element, Refusal};

/// The longest edge of a look's picture.
pub const LONGEST_EDGE: f64 = 1568.0;

/// The most controls one look lists.
pub const MOST_ELEMENTS: usize = 150;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Rect {
    pub fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Rect { x, y, width, height }
    }

    pub fn from_edges(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Rect { x: left, y: top, width: right - left, height: bottom - top }
    }

    pub fn right(&self) -> i32 {
        self.x + self.width
    }

    pub fn bottom(&self) -> i32 {
        self.y + self.height
    }

    pub fn is_empty(&self) -> bool {
        self.width <= 0 || self.height <= 0
    }

    pub fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.x && x < self.right() && y >= self.y && y < self.bottom()
    }

    /// The overlap of both, empty when they do not meet.
    pub fn intersect(&self, other: Rect) -> Rect {
        let (left, top) = (self.x.max(other.x), self.y.max(other.y));
        let (right, bottom) = (self.right().min(other.right()), self.bottom().min(other.bottom()));
        if right >= left && bottom >= top { Rect::from_edges(left, top, right, bottom) } else { Rect::default() }
    }
}

/// A screen cast's frames against the desktop's logical units, in which the portals place the
/// screens and move the pointer. The stream fills `filled` in each frame: GNOME sends a window
/// in a frame as large as the screen, with the window in a corner.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stream {
    pub filled: Rect,
    pub logical: (f64, f64),
}

impl Stream {
    /// The frame's pixels to one logical unit.
    pub fn density(&self) -> f64 {
        f64::from(self.filled.width) / self.logical.0
    }

    /// A pixel of the frame as a point of the stream.
    pub fn to_logical(&self, (x, y): (i32, i32)) -> (f64, f64) {
        let f = self.filled;
        (f64::from(x - f.x) * self.logical.0 / f64::from(f.width), f64::from(y - f.y) * self.logical.1 / f64::from(f.height))
    }

    /// A rectangle of the stream in logical units as the frame's pixels.
    pub fn to_frame(&self, r: Rect) -> Rect {
        let (kx, ky) = (f64::from(self.filled.width) / self.logical.0, f64::from(self.filled.height) / self.logical.1);
        let x = |v: i32| (f64::from(v) * kx).round() as i32;
        let y = |v: i32| (f64::from(v) * ky).round() as i32;
        Rect::new(self.filled.x + x(r.x), self.filled.y + y(r.y), x(r.width), y(r.height))
    }
}

/// A control as a walk finds it, in screen pixels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub role: String,
    pub name: String,
    pub bounds: Rect,
}

/// How far a share of this size shrinks into its picture.
pub fn scale(width: i32, height: i32) -> f64 {
    (LONGEST_EDGE / f64::from(width.max(height))).min(1.0)
}

/// The size of the picture a share of this size gets.
pub fn picture_size(width: i32, height: i32) -> (u32, u32) {
    let scale = scale(width, height);
    let side = |length: i32| round(f64::from(length) * scale).max(1) as u32;
    (side(width), side(height))
}

/// Clips the controls to the share, scales them into the picture and numbers them in reading
/// order, from `e1` on.
pub fn arrange(found: &[Found], area: Rect, scale: f64) -> Vec<Element> {
    let into_picture = |offset: i32| round(f64::from(offset) * scale);
    let mut placed: Vec<(&Found, Rect)> = found
        .iter()
        .filter_map(|f| {
            let r = f.bounds.intersect(area);
            let shown = Rect::from_edges(into_picture(r.x - area.x), into_picture(r.y - area.y), into_picture(r.right() - area.x), into_picture(r.bottom() - area.y));
            (!r.is_empty() && !shown.is_empty()).then_some((f, shown))
        })
        .collect();
    // A stable sort, so controls on the same spot stay in the order the walk met them.
    placed.sort_by_key(|(_, shown)| (shown.y, shown.x));
    placed
        .into_iter()
        .take(MOST_ELEMENTS)
        .enumerate()
        .map(|(i, (f, shown))| Element {
            r#ref: format!("e{}", i + 1),
            role: f.role.clone(),
            name: f.name.clone(),
            x: shown.x,
            y: shown.y,
            width: shown.width as u32,
            height: shown.height as u32,
        })
        .collect()
}

/// A point in the picture back on the screen, refused outside the share.
pub fn to_screen(area: Rect, x: f64, y: f64) -> Result<(i32, i32), Refusal> {
    let scale = scale(area.width, area.height);
    let (x, y) = (area.x + round(x / scale), area.y + round(y / scale));
    if !area.contains(x, y) {
        return Err(Refusal::new("The point lies outside the share."));
    }
    Ok((x, y))
}

/// Refuses a point on one of the app's own windows, which in a shared region would take the
/// input meant for the window below.
pub fn clear_of(own: &[Rect], x: i32, y: i32) -> Result<(), Refusal> {
    if own.iter().any(|r| r.contains(x, y)) {
        return Err(Refusal::new("That point lies on KnightSight itself."));
    }
    Ok(())
}

/// Where a ref points: the centre of its control.
pub fn centre(element: &Element) -> (f64, f64) {
    (f64::from(element.x) + f64::from(element.width) / 2.0, f64::from(element.y) + f64::from(element.height) / 2.0)
}

// Halves go to the even neighbour, as the panel has always rounded them.
fn round(value: f64) -> i32 {
    value.round_ties_even() as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(role: &str, name: &str, x: i32, y: i32, width: i32, height: i32) -> Found {
        Found { role: role.into(), name: name.into(), bounds: Rect::new(x, y, width, height) }
    }

    fn shown(e: &Element) -> String {
        format!("{} {} {},{} {}x{}", e.r#ref, e.name, e.x, e.y, e.width, e.height)
    }

    #[test]
    fn a_small_share_keeps_its_size() {
        assert_eq!(scale(800, 600), 1.0);
        assert_eq!(picture_size(800, 600), (800, 600));
    }

    #[test]
    fn a_large_share_shrinks_to_the_longest_edge() {
        assert_eq!(scale(3136, 1000), 0.5);
        assert_eq!(picture_size(3136, 1000), (1568, 500));
        assert_eq!(picture_size(1000, 3136), (500, 1568));
    }

    #[test]
    fn a_sliver_keeps_at_least_one_pixel() {
        assert_eq!(picture_size(10000, 1), (1568, 1));
    }

    #[test]
    fn a_share_without_size_does_not_scale() {
        assert_eq!(scale(0, 0), 1.0);
    }

    #[test]
    fn controls_come_in_reading_order_in_picture_coordinates() {
        let listed = arrange(
            &[
                found("button", "OK", 500, 700, 100, 40),
                found("edit", "Search", 120, 220, 400, 30),
                found("text", "Status", 50, 760, 200, 20),
                found("link", "Away", 1000, 220, 50, 20),
                found("checkbox", "Wrap", 110, 220, 10, 10),
            ],
            Rect::new(100, 200, 800, 600),
            0.5,
        );
        let listed: Vec<String> = listed.iter().map(shown).collect();
        assert_eq!(listed, ["e1 Wrap 5,10 5x5", "e2 Search 10,10 200x15", "e3 OK 200,250 50x20", "e4 Status 0,280 75x10"]);
    }

    #[test]
    fn controls_on_the_same_spot_keep_the_order_the_walk_met_them() {
        let listed = arrange(&[found("button", "Outer", 0, 0, 50, 20), found("text", "Inner", 0, 0, 30, 10)], Rect::new(0, 0, 100, 100), 1.0);
        assert_eq!(listed[0].name, "Outer");
        assert_eq!(listed[1].name, "Inner");
    }

    #[test]
    fn halves_round_to_the_even_pixel() {
        let listed = arrange(&[found("button", "A", 1, 3, 4, 4)], Rect::new(0, 0, 100, 100), 0.5);
        assert_eq!((listed[0].x, listed[0].y, listed[0].width, listed[0].height), (0, 2, 2, 2));
    }

    #[test]
    fn a_control_shrunk_to_nothing_is_left_out() {
        assert!(arrange(&[found("button", "Dot", 10, 10, 1, 1)], Rect::new(0, 0, 3136, 100), 0.2).is_empty());
    }

    #[test]
    fn a_look_lists_at_most_a_hundred_and_fifty_controls() {
        let found: Vec<Found> = (0..200).map(|i| found("listitem", &format!("Row {i}"), 0, i * 10, 100, 10)).collect();
        let listed = arrange(&found, Rect::new(0, 0, 100, 2000), 1.0);
        assert_eq!(listed.len(), 150);
        assert_eq!(listed[149].r#ref, "e150");
        assert_eq!(listed[149].name, "Row 149");
    }

    #[test]
    fn a_ref_stands_for_the_centre_of_its_control() {
        let listed = arrange(&[found("button", "Add", 430, 40, 60, 31)], Rect::new(0, 0, 600, 400), 1.0);
        assert_eq!(centre(&listed[0]), (460.0, 55.5));
    }

    #[test]
    fn a_picture_point_lands_on_the_screen_through_the_scale() {
        let area = Rect::new(100, 50, 3136, 1000);
        assert_eq!(to_screen(area, 10.0, 20.0), Ok((120, 90)));
        assert_eq!(to_screen(area, 0.25, 0.0), Ok((100, 50)));
    }

    #[test]
    fn a_point_outside_the_share_is_refused() {
        let area = Rect::new(100, 50, 800, 600);
        assert_eq!(to_screen(area, 800.0, 10.0), Err(Refusal::new("The point lies outside the share.")));
        assert_eq!(to_screen(area, -1.0, 10.0), Err(Refusal::new("The point lies outside the share.")));
        assert_eq!(to_screen(area, 799.0, 599.0), Ok((899, 649)));
    }

    #[test]
    fn a_point_on_the_panel_is_refused() {
        let own = [Rect::new(660, 418, 600, 244), Rect::new(1300, 100, 320, 480)];
        let refused = Err(Refusal::new("That point lies on KnightSight itself."));
        assert_eq!(clear_of(&own, 660, 418), refused);
        assert_eq!(clear_of(&own, 1400, 300), refused);
    }

    #[test]
    fn a_point_beside_the_panel_passes() {
        let own = [Rect::new(660, 418, 600, 244)];
        assert_eq!(clear_of(&own, 1260, 500), Ok(()));
        assert_eq!(clear_of(&own, 700, 417), Ok(()));
        assert_eq!(clear_of(&[], 700, 500), Ok(()));
    }

    // GNOME sends a window at twice the density in a frame as large as the screen.
    #[test]
    fn a_window_cast_counts_in_the_part_of_the_frame_it_fills() {
        let stream = Stream { filled: Rect::new(0, 0, 1600, 1000), logical: (800.0, 500.0) };
        assert_eq!(stream.density(), 2.0);
        assert_eq!(stream.to_logical((800, 500)), (400.0, 250.0));
        let shifted = Stream { filled: Rect::new(10, 20, 800, 500), logical: (800.0, 500.0) };
        assert_eq!(shifted.to_logical((410, 270)), (400.0, 250.0));
    }

    #[test]
    fn logical_units_of_a_stream_land_on_the_pixels_it_fills() {
        let stream = Stream { filled: Rect::new(10, 20, 1600, 1000), logical: (800.0, 500.0) };
        assert_eq!(stream.to_frame(Rect::new(100, 50, 200, 100)), Rect::new(210, 120, 400, 200));
    }

    #[test]
    fn rectangles_that_do_not_meet_overlap_in_nothing() {
        assert!(Rect::new(0, 0, 10, 10).intersect(Rect::new(20, 20, 5, 5)).is_empty());
        assert_eq!(Rect::new(0, 0, 10, 10).intersect(Rect::new(5, 5, 10, 10)), Rect::new(5, 5, 5, 5));
    }
}
