//! Where the desk's picture lies in the window that shows it.

use knightsight_tisch::setup::Size;

/// As large as fits, in the middle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    pub x: f64,
    pub y: f64,
    pub scale: f64,
}

impl Place {
    pub fn fit(desk: Size, width: f64, height: f64) -> Place {
        let (across, down) = (f64::from(desk.width), f64::from(desk.height));
        let scale = (width / across).min(height / down);
        Place { x: (width - across * scale) / 2.0, y: (height - down * scale) / 2.0, scale }
    }

    /// The desk's pixel under a point in the window, its nearest one beside the picture.
    pub fn on_desk(self, desk: Size, (x, y): (f64, f64)) -> (i32, i32) {
        let within = |at: f64, end: f64| (at / self.scale).clamp(0.0, end - 1.0) as i32;
        (within(x - self.x, f64::from(desk.width)), within(y - self.y, f64::from(desk.height)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DESK: Size = Size { width: 1280, height: 800 };

    #[test]
    fn the_desk_fits_into_the_window_and_sits_in_the_middle() {
        assert_eq!(Place::fit(DESK, 1280.0, 800.0), Place { x: 0.0, y: 0.0, scale: 1.0 });
        assert_eq!(Place::fit(DESK, 640.0, 800.0), Place { x: 0.0, y: 200.0, scale: 0.5 });
        assert_eq!(Place::fit(DESK, 2000.0, 800.0), Place { x: 360.0, y: 0.0, scale: 1.0 });
    }

    #[test]
    fn a_point_in_the_window_lands_on_the_desks_pixel_under_it() {
        let place = Place::fit(DESK, 640.0, 800.0);
        assert_eq!(place.on_desk(DESK, (320.0, 400.0)), (640, 400));
        assert_eq!(place.on_desk(DESK, (10.0, 0.0)), (20, 0));
        assert_eq!(place.on_desk(DESK, (640.0, 800.0)), (1279, 799));
    }
}
