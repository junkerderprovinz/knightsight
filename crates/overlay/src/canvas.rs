//! The measures every canvas draws with, whichever library paints it.

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Area {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Area {
    pub fn new(x: f32, y: f32, width: f32, height: f32) -> Area {
        Area { x, y, width, height }
    }

    pub fn grown(self, by: f32) -> Area {
        Area::new(self.x - by, self.y - by, self.width + 2.0 * by, self.height + 2.0 * by)
    }

    pub fn moved(self, dx: f32, dy: f32) -> Area {
        Area::new(self.x + dx, self.y + dy, self.width, self.height)
    }
}

impl From<crate::Rect> for Area {
    fn from(r: crate::Rect) -> Area {
        Area::new(r.x as f32, r.y as f32, r.width as f32, r.height as f32)
    }
}

/// How text sits in its area.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    /// From the left edge, centred from top to bottom, cut with an ellipsis where it runs out.
    Left,
    Centre,
}
