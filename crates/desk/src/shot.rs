//! A picture of the share in plain RGB, which every desk takes and the look sends as PNG.

use image::codecs::png::PngEncoder;
use image::imageops::{self, FilterType};
use image::{ExtendedColorType, ImageEncoder, RgbImage};

#[cfg(any(windows, target_os = "linux", test))]
use crate::geometry::Rect;

/// A picture in rows of RGB pixels from the top.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shot {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

impl Shot {
    /// The part of the picture inside `area`, which must lie within it.
    #[cfg(windows)]
    pub(crate) fn crop(&self, area: Rect) -> Shot {
        let row = self.width as usize * 3;
        let (left, width) = (area.x as usize * 3, area.width as usize * 3);
        let pixels = self.pixels.chunks_exact(row).skip(area.y as usize).take(area.height as usize).flat_map(|line| &line[left..left + width]).copied().collect();
        Shot { width: area.width as u32, height: area.height as u32, pixels }
    }

    /// Lays `other` over this picture with its top left corner at `x`, `y`, clipped to the edges.
    #[cfg(any(windows, target_os = "linux", test))]
    pub(crate) fn paint(&mut self, other: &Shot, x: i32, y: i32) {
        let overlap = Rect::new(x, y, other.width as i32, other.height as i32).intersect(Rect::new(0, 0, self.width as i32, self.height as i32));
        if overlap.is_empty() {
            return;
        }
        let width = overlap.width as usize * 3;
        for row in overlap.y..overlap.bottom() {
            let to = (row as usize * self.width as usize + overlap.x as usize) * 3;
            let from = ((row - y) as usize * other.width as usize + (overlap.x - x) as usize) * 3;
            self.pixels[to..to + width].copy_from_slice(&other.pixels[from..from + width]);
        }
    }

    /// The picture scaled to this size, as PNG.
    pub fn png(&self, width: u32, height: u32) -> Vec<u8> {
        let mut image = RgbImage::from_raw(self.width, self.height, self.pixels.clone()).expect("a shot holds three bytes for every pixel");
        if (width, height) != (self.width, self.height) {
            image = imageops::resize(&image, width, height, FilterType::CatmullRom);
        }
        let mut png = Vec::new();
        PngEncoder::new(&mut png)
            .write_image(image.as_raw(), width, height, ExtendedColorType::Rgb8)
            .expect("encoding into memory does not fail");
        png
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Each pixel carries its own coordinates, so a test can tell where it came from.
    fn numbered(width: u32, height: u32) -> Shot {
        let pixels = (0..height).flat_map(|y| (0..width).flat_map(move |x| [x as u8, y as u8, 0])).collect();
        Shot { width, height, pixels }
    }

    fn plain(width: u32, height: u32, value: u8) -> Shot {
        Shot { width, height, pixels: vec![value; (width * height * 3) as usize] }
    }

    fn at(shot: &Shot, x: u32, y: u32) -> [u8; 3] {
        let i = ((y * shot.width + x) * 3) as usize;
        [shot.pixels[i], shot.pixels[i + 1], shot.pixels[i + 2]]
    }

    #[test]
    #[cfg(windows)]
    fn a_crop_keeps_the_pixels_inside_the_area() {
        let crop = numbered(10, 8).crop(Rect::new(2, 3, 4, 2));
        assert_eq!((crop.width, crop.height), (4, 2));
        assert_eq!(at(&crop, 0, 0), [2, 3, 0]);
        assert_eq!(at(&crop, 3, 1), [5, 4, 0]);
    }

    #[test]
    fn a_popup_is_painted_over_the_window_at_its_offset() {
        let mut shot = plain(10, 10, 0);
        shot.paint(&plain(3, 2, 9), 4, 5);
        assert_eq!(at(&shot, 4, 5), [9, 9, 9]);
        assert_eq!(at(&shot, 6, 6), [9, 9, 9]);
        assert_eq!(at(&shot, 7, 6), [0, 0, 0]);
        assert_eq!(at(&shot, 4, 7), [0, 0, 0]);
    }

    #[test]
    fn a_popup_reaching_past_the_window_is_clipped() {
        let mut shot = plain(4, 4, 0);
        shot.paint(&numbered(4, 4), -2, 2);
        assert_eq!(at(&shot, 0, 2), [2, 0, 0]);
        assert_eq!(at(&shot, 1, 3), [3, 1, 0]);
        assert_eq!(at(&shot, 2, 2), [0, 0, 0]);
        assert_eq!(shot.pixels.len(), 48);
    }

    #[test]
    fn a_popup_wholly_outside_leaves_the_picture_alone() {
        let mut shot = plain(4, 4, 1);
        shot.paint(&plain(2, 2, 9), 10, -10);
        assert_eq!(shot, plain(4, 4, 1));
    }

    #[test]
    fn the_picture_is_a_png_of_the_size_asked() {
        let png = numbered(20, 10).png(10, 5);
        assert_eq!(&png[1..4], b"PNG");
        let width = u32::from_be_bytes(png[16..20].try_into().unwrap());
        let height = u32::from_be_bytes(png[20..24].try_into().unwrap());
        assert_eq!((width, height), (10, 5));
    }
}
