//! Where the pinboard's bar stands over the share and which of its window takes the mouse. The
//! bar is a see-through window larger than what it shows, so the page reports the boxes it
//! draws and every other point lets the mouse through to the share.

use knightsight_desk::geometry::Rect;
use serde::Deserialize;

/// How far above the share's bottom edge the bar stands until it is dragged.
pub const INSET: i32 = 16;

/// How far a note's card stands off the mark it belongs to.
const GAP: i32 = 12;

/// Where a card of `size` goes beside `spot`, as in 1.x: right of it, else left, else below,
/// and on `work` either way.
pub fn beside(spot: Rect, (width, height): (i32, i32), work: Rect) -> (i32, i32) {
    let (right, bottom) = (work.x + work.width, work.y + work.height);
    let y = spot.y.max(work.y).min(bottom - height);
    if spot.x + spot.width + GAP + width <= right {
        return (spot.x + spot.width + GAP, y);
    }
    if spot.x - GAP - width >= work.x {
        return (spot.x - GAP - width, y);
    }
    (spot.x.max(work.x).min(right - width), (spot.y + spot.height + GAP).min(bottom - height))
}

/// Where a window goes so that the card it draws at `card`, in its logical pixels, stands beside
/// `spot`. The window is larger than the card, so what the card lifts out of itself, such as a
/// tooltip, has room around it.
pub fn card_window(spot: Rect, card: Solid, scale: f64, work: Rect) -> (i32, i32) {
    let px = |v: f64| (v * scale).round() as i32;
    let (x, y) = beside(spot, (px(card.width), px(card.height)), work);
    (x - px(card.x), y - px(card.y))
}

/// A box the page draws, in the window's logical pixels from its top left corner.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct Solid {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// Whether a point of the window lies on something the page draws.
pub fn holds(solids: &[Solid], x: f64, y: f64) -> bool {
    solids.iter().any(|s| x >= s.x && x < s.x + s.width && y >= s.y && y < s.y + s.height)
}

/// The bar's place, which stays where it was dragged to relative to the share for as long as
/// the panel runs.
#[derive(Debug, Default)]
pub struct Spot {
    offset: Option<(i32, i32)>,
}

impl Spot {
    /// Where a bar of this size goes over the share in `area`: at its bottom until it is dragged,
    /// under a share too low to hold it, and on `work` where the screen is known.
    pub fn place(&self, area: Rect, (width, height): (i32, i32), work: Option<Rect>) -> (i32, i32) {
        let (x, y) = match self.offset {
            Some((dx, dy)) => (area.x + dx, area.y + dy),
            None if area.height < 3 * height => (area.x + (area.width - width) / 2, area.bottom() + INSET),
            None => (area.x + (area.width - width) / 2, area.bottom() - INSET - height),
        };
        match work {
            Some(work) => (x.min(work.right() - width).max(work.x), y.min(work.bottom() - height).max(work.y)),
            None => (x, y),
        }
    }

    pub fn reset(&mut self) {
        self.offset = None;
    }

    pub fn dragged(&mut self, to: (i32, i32), area: Rect) {
        self.offset = Some((to.0 - area.x, to.1 - area.y));
    }
}

/// Whether a bar at `y` has more of the screen above it than below.
pub fn stands_low(y: i32, height: i32, work: Rect) -> bool {
    y - work.y > work.bottom() - (y + height)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHARE: Rect = Rect { x: 100, y: 50, width: 1000, height: 700 };
    const SCREEN: Rect = Rect { x: 0, y: 0, width: 1920, height: 1040 };

    const BAR: (i32, i32) = (600, 56);

    #[test]
    fn the_bar_starts_centred_at_the_bottom_of_the_share() {
        assert_eq!(Spot::default().place(SHARE, BAR, Some(SCREEN)), (300, 678));
    }

    #[test]
    fn the_bar_starts_under_a_share_too_low_to_hold_it() {
        let strip = Rect { height: 160, ..SHARE };
        assert_eq!(Spot::default().place(strip, BAR, Some(SCREEN)), (300, 226));
    }

    #[test]
    fn a_dragged_bar_keeps_its_place_on_the_share_when_it_opens_again() {
        let mut spot = Spot::default();
        spot.dragged((420, 600), SHARE);
        let moved_share = Rect { x: 200, y: 80, ..SHARE };
        assert_eq!(spot.place(moved_share, BAR, Some(SCREEN)), (520, 630));
    }

    #[test]
    fn a_dragged_bar_goes_back_to_the_bottom_of_the_share() {
        let mut spot = Spot::default();
        spot.dragged((420, 600), SHARE);
        spot.reset();
        assert_eq!(spot.place(SHARE, BAR, Some(SCREEN)), (300, 678));
    }

    #[test]
    fn the_whole_bar_stays_on_the_screen() {
        let mut spot = Spot::default();
        spot.dragged((1800, 1030), SHARE);
        assert_eq!(spot.place(SHARE, BAR, Some(SCREEN)), (1320, 984));
        spot.dragged((-500, -40), SHARE);
        assert_eq!(spot.place(SHARE, BAR, Some(SCREEN)), (0, 0));
    }

    #[test]
    fn without_a_known_screen_the_place_is_taken_as_it_is() {
        let wide = Rect { x: -50, y: 0, width: 800, height: 300 };
        assert_eq!(Spot::default().place(wide, BAR, None), (50, 228));
    }

    #[test]
    fn a_bar_stands_low_with_more_of_the_screen_above_it() {
        assert!(stands_low(700, 56, SCREEN));
        assert!(!stands_low(100, 56, SCREEN));
    }

    const CARD: (i32, i32) = (300, 200);
    const LAPTOP: Rect = Rect { x: 0, y: 0, width: 1440, height: 900 };

    #[test]
    fn a_card_stands_right_of_its_mark() {
        assert_eq!(beside(Rect::new(100, 100, 50, 50), CARD, LAPTOP), (162, 100));
    }

    #[test]
    fn a_card_without_room_on_the_right_stands_left_and_stays_on_the_screen() {
        assert_eq!(beside(Rect::new(1200, 800, 50, 50), CARD, LAPTOP), (888, 700));
    }

    #[test]
    fn a_card_without_room_on_either_side_goes_below_its_mark() {
        let narrow = Rect { width: 400, ..LAPTOP };
        assert_eq!(beside(Rect::new(100, 100, 50, 50), CARD, narrow), (100, 162));
        assert_eq!(beside(Rect::new(250, 800, 140, 50), CARD, narrow), (100, 700));
    }

    #[test]
    fn the_card_windows_corner_leaves_room_for_what_is_drawn_around_the_card() {
        let card = Solid { x: 16.0, y: 16.0, width: 464.0, height: 280.0 };
        assert_eq!(card_window(Rect::new(100, 100, 50, 50), card, 1.5, LAPTOP), (138, 76));
    }

    #[test]
    fn only_the_drawn_boxes_take_the_mouse() {
        let solids = [Solid { x: 0.0, y: 0.0, width: 600.0, height: 56.0 }, Solid { x: 0.0, y: 72.0, width: 464.0, height: 300.0 }];
        assert!(holds(&solids, 10.0, 10.0));
        assert!(holds(&solids, 463.0, 371.0));
        assert!(!holds(&solids, 700.0, 10.0));
        assert!(!holds(&solids, 10.0, 60.0));
        assert!(!holds(&solids, 500.0, 200.0));
        assert!(!holds(&[], 10.0, 10.0));
    }
}
