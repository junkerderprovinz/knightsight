//! How the frame and its label look from one tick to the next: grey while the share is only
//! chosen, the accent once it is shared, pulsing towards orange while the assistant works and
//! orange for a moment after each action.

use crate::Rect;
use crate::colour::{ACCENT, NEUTRAL, Rgb, WARNING};
use crate::motion::{self, Motion};

/// A request less than this long ago counts as work in progress, so the frame stays lit through
/// the pauses between the steps of one task.
pub const WORK_SPAN: u64 = 5000;
/// How long the frame turns orange after an action.
pub const BUSY_SPAN: u64 = 800;
const PULSE_PERIOD: u64 = 1400;

/// What one tick draws.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Look {
    pub colour: Rgb,
    pub width: i32,
    /// The label's opacity, eased, and the pulse that lights its dot. `None` while it is out.
    pub badge: Option<(f32, f32)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Glow {
    colour: Rgb,
    badge: f32,
    last: Option<u64>,
    /// When the assistant last asked for something, in milliseconds on the same clock as `tick`.
    pub request: Option<u64>,
    pub busy_until: u64,
}

impl Default for Glow {
    fn default() -> Self {
        Glow { colour: NEUTRAL, badge: 0.0, last: None, request: None, busy_until: 0 }
    }
}

impl Glow {
    pub fn working(&self, now: u64, shared: bool) -> bool {
        shared && self.request.is_some_and(|r| now.saturating_sub(r) < WORK_SPAN)
    }

    /// `k` is the share's screen scale against 96 DPI.
    pub fn tick(&mut self, now: u64, shared: bool, k: f32, motion: Motion) -> Look {
        let elapsed = self.last.map_or(0.0, |last| now.saturating_sub(last) as f32);
        self.last = Some(now);
        let working = self.working(now, shared);
        let pulse = motion.pulse(now, PULSE_PERIOD);
        let mut width = (3.0 * k).round() as i32;
        let target = if !shared {
            NEUTRAL
        } else if now < self.busy_until {
            WARNING
        } else if working {
            width += (2.0 * k * pulse).round() as i32;
            ACCENT.mix(WARNING, pulse)
        } else {
            ACCENT
        };
        let step = if !motion.on || working { 1.0 } else { (elapsed / motion.control()).min(1.0) };
        self.colour = self.colour.mix(target, step);
        self.badge = motion::step(self.badge, if working { 1.0 } else { 0.0 }, elapsed, motion.content());
        let badge = (self.badge > 0.0).then(|| (motion::ease(self.badge), pulse));
        Look { colour: self.colour, width, badge }
    }
}

/// The four strips around the share, so nothing covers what is shared: top and bottom span the
/// corners, the sides fit between them.
pub fn edges(area: Rect, width: i32) -> [Rect; 4] {
    let outer = Rect::new(area.x - width, area.y - width, area.width + 2 * width, area.height + 2 * width);
    [
        Rect::new(outer.x, outer.y, outer.width, width),
        Rect::new(outer.x, outer.bottom() - width, outer.width, width),
        Rect::new(outer.x, area.y, width, area.height),
        Rect::new(outer.right() - width, area.y, width, area.height),
    ]
}

/// The soft shadow around the label's pill.
pub fn badge_shadow(k: f32) -> f32 {
    8.0 * k
}

/// The label's window for text this wide, its shadow included.
pub fn badge_size(text_width: f32, k: f32) -> (i32, i32) {
    let shadow = badge_shadow(k);
    ((text_width + 40.0 * k + 2.0 * shadow).ceil() as i32, (30.0 * k + 2.0 * shadow).ceil() as i32)
}

/// Above the top right corner of the frame, or inside it when the share reaches the top of its
/// screen.
pub fn badge_spot(area: Rect, size: (i32, i32), screen_top: i32, k: f32) -> (i32, i32) {
    let px = |v: f32| (v * k) as i32;
    let (shadow, gap, outer) = (px(8.0), px(6.0), px(5.0));
    let spot = (area.right() + outer - size.0 + shadow, area.y - outer - gap - size.1 + shadow);
    if spot.1 >= screen_top {
        return spot;
    }
    (area.right() - px(10.0) - size.0 + shadow, area.y + px(10.0) - shadow)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ON: Motion = Motion { on: true };
    const OFF: Motion = Motion { on: false };

    #[test]
    fn a_chosen_share_is_framed_in_grey() {
        let look = Glow::default().tick(0, false, 1.0, ON);
        assert_eq!((look.colour, look.width, look.badge), (NEUTRAL, 3, None));
    }

    #[test]
    fn a_shared_share_eases_into_the_accent() {
        let mut glow = Glow::default();
        glow.tick(0, true, 1.0, ON);
        let halfway = glow.tick(75, true, 1.0, ON).colour;
        assert_ne!(halfway, NEUTRAL);
        assert_ne!(halfway, ACCENT);
        assert_eq!(glow.tick(1000, true, 1.0, ON).colour, ACCENT);
    }

    #[test]
    fn without_motion_the_frame_changes_colour_at_once() {
        let mut glow = Glow::default();
        glow.tick(0, true, 1.0, OFF);
        assert_eq!(glow.tick(15, true, 1.0, OFF).colour, ACCENT);
    }

    #[test]
    fn an_action_turns_the_frame_orange_for_a_moment() {
        let mut glow = Glow { busy_until: 800, ..Glow::default() };
        assert_eq!(glow.tick(100, true, 1.0, OFF).colour, WARNING);
        assert_eq!(glow.tick(900, true, 1.0, OFF).colour, ACCENT);
    }

    #[test]
    fn work_pulses_the_frame_wider_and_shows_the_label() {
        let mut glow = Glow { request: Some(0), ..Glow::default() };
        let look = glow.tick(700, true, 2.0, ON);
        assert_eq!(look.colour, WARNING);
        assert_eq!(look.width, 10);
        assert!(glow.tick(1000, true, 2.0, ON).badge.is_some_and(|(alpha, _)| alpha == 1.0));
    }

    #[test]
    fn the_label_fades_once_work_has_rested() {
        let mut glow = Glow { request: Some(0), ..Glow::default() };
        glow.tick(0, true, 1.0, ON);
        glow.tick(300, true, 1.0, ON);
        assert!(glow.working(4999, true));
        assert!(!glow.working(5000, true));
        glow.tick(5000, true, 1.0, ON);
        assert_eq!(glow.tick(5300, true, 1.0, ON).badge, None);
    }

    #[test]
    fn work_on_a_share_not_yet_shared_does_not_count() {
        assert!(!Glow { request: Some(0), ..Glow::default() }.working(10, false));
    }

    #[test]
    fn the_edges_surround_the_share_without_covering_it() {
        let [top, bottom, left, right] = edges(Rect::new(100, 50, 400, 300), 3);
        assert_eq!(top, Rect::new(97, 47, 406, 3));
        assert_eq!(bottom, Rect::new(97, 350, 406, 3));
        assert_eq!(left, Rect::new(97, 50, 3, 300));
        assert_eq!(right, Rect::new(500, 50, 3, 300));
    }

    #[test]
    fn the_label_sits_above_the_top_right_corner() {
        let size = badge_size(80.0, 1.0);
        assert_eq!(size, (136, 46));
        assert_eq!(badge_spot(Rect::new(100, 200, 400, 300), size, 0, 1.0), (377, 151));
    }

    #[test]
    fn the_label_moves_inside_a_share_at_the_top_of_its_screen() {
        assert_eq!(badge_spot(Rect::new(100, 20, 400, 300), (136, 46), 0, 1.0), (362, 22));
    }
}
