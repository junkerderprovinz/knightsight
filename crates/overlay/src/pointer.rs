//! The assistant's arrow, which glides to where it acts while the person's own pointer stays
//! put, rings once per click and fades out after the assistant has rested a while. Times count
//! in milliseconds on one clock, spots from the share's top left corner so the arrow moves along
//! with a shared window.

use crate::motion::{self, Motion};

/// How long the arrow stays after the assistant's last action.
const LINGER: f64 = 4000.0;
const RING_SPAN: f64 = 400.0;
const RING_GAP: f64 = 150.0;

/// The arrow's outline at 96 DPI, its tip at the origin.
pub const SHAPE: [(f32, f32); 7] = [(0.0, 0.0), (0.0, 17.5), (4.2, 13.6), (7.2, 20.0), (9.9, 18.8), (7.0, 12.6), (12.4, 12.6)];
/// Half the side of the arrow's window at 96 DPI.
pub const REACH: f32 = 26.0;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Pointer {
    /// The window the arrow points into, which it stacks right above.
    target: Option<isize>,
    from: (f32, f32),
    to: (f32, f32),
    appeared: f64,
    moved: f64,
    arrived: f64,
    rings: u32,
}

/// What to draw this tick.
#[derive(Debug, Clone, PartialEq)]
pub struct Sprite {
    pub over: isize,
    pub spot: (f32, f32),
    pub alpha: f32,
    /// Each ring's radius at 96 DPI and its opacity.
    pub rings: Vec<(f32, f32)>,
    /// Still gliding or ringing, so the next tick draws something new.
    pub moving: bool,
}

impl Pointer {
    /// Starts the way to the spot and says how long the action should wait for the arrow.
    pub fn aim(&mut self, now: f64, over: isize, spot: (i32, i32), clicks: u32, motion: Motion) -> f64 {
        let span = f64::from(motion.content());
        let spot = (spot.0 as f32, spot.1 as f32);
        let fresh = self.target.is_none() || self.remaining(now, span) <= 0.0;
        if fresh {
            self.appeared = now;
        }
        self.from = if fresh { spot } else { self.at(now, span) };
        self.to = spot;
        self.target = Some(over);
        self.moved = now;
        self.arrived = now + span;
        self.rings = if span > 0.0 { clicks } else { 0 };
        span
    }

    /// Holds the arrow where it stands while keys go in, instead of letting it fade out.
    pub fn keep(&mut self, now: f64, motion: Motion) {
        if self.target.is_some() && self.remaining(now, f64::from(motion.content())) > 0.0 {
            self.arrived = now;
        }
    }

    pub fn vanish(&mut self) {
        self.target = None;
    }

    /// The arrow as it stands, or `None` once it has faded out, which also puts it away.
    pub fn sprite(&mut self, now: f64, motion: Motion) -> Option<Sprite> {
        let span = f64::from(motion.content());
        let over = self.target?;
        let left = self.remaining(now, span);
        if left <= 0.0 {
            self.vanish();
            return None;
        }
        let alpha = if span <= 0.0 { 1.0 } else { ((now - self.appeared).min(left) / span).clamp(0.0, 1.0) as f32 };
        let since = now - self.arrived;
        let rings = (0..self.rings)
            .filter_map(|i| {
                let u = (since - f64::from(i) * RING_GAP) / RING_SPAN;
                (0.0..1.0).contains(&u).then(|| (6.0 + 16.0 * motion::ease(u as f32), 1.0 - u as f32))
            })
            .collect();
        let ringing = self.rings > 0 && since < RING_SPAN + RING_GAP * f64::from(self.rings - 1);
        Some(Sprite { over, spot: self.at(now, span), alpha, rings, moving: now - self.moved < span || ringing })
    }

    fn at(&self, now: f64, span: f64) -> (f32, f32) {
        let t = if span > 0.0 { ((now - self.moved) / span).min(1.0) as f32 } else { 1.0 };
        let e = motion::ease(t);
        (self.from.0 + (self.to.0 - self.from.0) * e, self.from.1 + (self.to.1 - self.from.1) * e)
    }

    fn remaining(&self, now: f64, span: f64) -> f64 {
        self.arrived - now + LINGER + span
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ON: Motion = Motion { on: true };
    const OFF: Motion = Motion { on: false };

    #[test]
    fn the_action_waits_while_the_arrow_glides() {
        let mut pointer = Pointer::default();
        assert_eq!(pointer.aim(0.0, 7, (10, 10), 1, ON), 220.0);
        assert_eq!(pointer.aim(0.0, 7, (10, 10), 1, OFF), 0.0);
    }

    #[test]
    fn a_fresh_arrow_appears_on_its_spot_and_fades_in() {
        let mut pointer = Pointer::default();
        pointer.aim(0.0, 7, (100, 50), 0, ON);
        let first = pointer.sprite(0.0, ON).unwrap();
        assert_eq!((first.over, first.spot, first.alpha), (7, (100.0, 50.0), 0.0));
        assert_eq!(pointer.sprite(220.0, ON).unwrap().alpha, 1.0);
    }

    #[test]
    fn a_second_aim_glides_from_where_the_arrow_stands() {
        let mut pointer = Pointer::default();
        pointer.aim(0.0, 7, (0, 0), 0, ON);
        pointer.aim(1000.0, 7, (100, 0), 0, ON);
        let halfway = pointer.sprite(1110.0, ON).unwrap();
        assert!(halfway.moving);
        assert!(halfway.spot.0 > 50.0 && halfway.spot.0 < 100.0);
        assert_eq!(halfway.alpha, 1.0);
        let there = pointer.sprite(1300.0, ON).unwrap();
        assert_eq!(there.spot, (100.0, 0.0));
        assert!(!there.moving);
    }

    #[test]
    fn a_double_click_rings_twice_one_after_the_other() {
        let mut pointer = Pointer::default();
        pointer.aim(0.0, 7, (0, 0), 2, ON);
        assert_eq!(pointer.sprite(220.0, ON).unwrap().rings, vec![(6.0, 1.0)]);
        assert_eq!(pointer.sprite(220.0 + 200.0, ON).unwrap().rings.len(), 2);
        assert!(pointer.sprite(220.0 + 500.0, ON).unwrap().moving);
        let after = pointer.sprite(220.0 + 560.0, ON).unwrap();
        assert!(after.rings.is_empty());
        assert!(!after.moving);
    }

    #[test]
    fn without_motion_the_arrow_shows_at_once_and_never_rings() {
        let mut pointer = Pointer::default();
        pointer.aim(0.0, 7, (5, 5), 2, OFF);
        let sprite = pointer.sprite(0.0, OFF).unwrap();
        assert_eq!((sprite.alpha, sprite.rings.len(), sprite.moving), (1.0, 0, false));
    }

    #[test]
    fn the_arrow_fades_out_after_the_assistant_rests() {
        let mut pointer = Pointer::default();
        pointer.aim(0.0, 7, (5, 5), 0, ON);
        assert_eq!(pointer.sprite(220.0 + 4000.0, ON).unwrap().alpha, 1.0);
        assert!(pointer.sprite(220.0 + 4110.0, ON).unwrap().alpha < 1.0);
        assert_eq!(pointer.sprite(220.0 + 4220.0, ON), None);
        assert_eq!(pointer.target, None);
    }

    #[test]
    fn keeping_holds_the_arrow_while_keys_go_in() {
        let mut pointer = Pointer::default();
        pointer.aim(0.0, 7, (5, 5), 0, ON);
        pointer.keep(4000.0, ON);
        assert_eq!(pointer.sprite(8000.0, ON).unwrap().alpha, 1.0);
    }

    #[test]
    fn keeping_does_not_bring_back_an_arrow_that_faded() {
        let mut pointer = Pointer::default();
        pointer.aim(0.0, 7, (5, 5), 0, ON);
        pointer.keep(9000.0, ON);
        assert_eq!(pointer.sprite(9000.0, ON), None);
    }
}
