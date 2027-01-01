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

/// Lays the shadow of a box over a picture of four bytes a pixel, alpha last, blurred by a
/// Gaussian of this deviation as CSS blurs a box-shadow.
pub fn shade(pixels: &mut [u8], width: usize, r: Area, deviation: f32, opacity: f32) {
    // How much of the blurred span covers each of the first `count` pixels.
    let cover = |from: f32, length: f32, count: usize| -> Vec<f32> {
        // A logistic curve that stays within 0.0002 of the normal distribution.
        let below = |x: f32| 1.0 / (1.0 + (-1.5976 * x - 0.07056 * x.powi(3)).exp());
        (0..count).map(|i| i as f32 + 0.5 - from).map(|at| below(at / deviation) - below((at - length) / deviation)).collect()
    };
    let across = cover(r.x, r.width, width);
    let down = cover(r.y, r.height, pixels.len() / (4 * width));
    for (row, y) in pixels.chunks_exact_mut(4 * width).zip(down) {
        for (pixel, x) in row.as_chunks_mut::<4>().0.iter_mut().zip(&across) {
            let alpha = (255.0 * opacity * x * y).round() as u32;
            if alpha > 0 {
                *pixel = pixel.map(|value| (u32::from(value) * (255 - alpha) / 255) as u8);
                pixel[3] += alpha as u8;
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Weight {
    Regular,
    SemiBold,
    Bold,
}

impl Weight {
    /// Noto Sans in this weight, cut down to the Latin, Greek and Cyrillic letters.
    pub fn face(self) -> &'static [u8] {
        match self {
            Weight::Regular => include_bytes!("../fonts/NotoSans-Regular.ttf"),
            Weight::SemiBold => include_bytes!("../fonts/NotoSans-SemiBold.ttf"),
            Weight::Bold => include_bytes!("../fonts/NotoSans-Bold.ttf"),
        }
    }
}

/// How text sits in its area.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    /// From the edge its first letter is read from, centred from top to bottom, cut with an
    /// ellipsis where it runs out.
    Start,
    Centre,
}

/// Whether a text is read from the right, which its first letter decides.
pub fn right_to_left(text: &str) -> bool {
    text.chars()
        .find(|c| c.is_alphabetic())
        .is_some_and(|c| matches!(c, '\u{590}'..='\u{8ff}' | '\u{fb1d}'..='\u{fdff}' | '\u{fe70}'..='\u{feff}'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_letter_decides_where_a_text_starts() {
        assert!(right_to_left("שיתוף"));
        assert!(right_to_left("\"مشاركة\" Ctrl+S"));
        assert!(!right_to_left("Ctrl+S للمشاركة"));
        assert!(!right_to_left("123"));
        assert!(!right_to_left("共有"));
    }

    fn shadow(height: f32) -> Vec<u8> {
        let mut pixels = vec![0; 4 * 200 * 200];
        shade(&mut pixels, 200, Area::new(50.0, 100.0 - height / 2.0, 100.0, height), 10.0, 0.5);
        pixels.as_chunks::<4>().0.iter().map(|pixel| pixel[3]).collect()
    }

    #[test]
    fn a_shadow_fades_without_steps() {
        let shadow = shadow(100.0);
        let row = &shadow[200 * 100..][..100];
        assert_eq!(row[0], 0);
        assert!(row[99] > 125);
        assert!(row.windows(2).all(|pair| pair[1] >= pair[0] && pair[1] - pair[0] <= 6));
    }

    #[test]
    fn a_box_flatter_than_its_blur_casts_a_fainter_shadow() {
        assert!(shadow(10.0)[200 * 100 + 100] < 55);
    }
}
