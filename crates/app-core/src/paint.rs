//! Draws the marks into the pictures that go to the assistant, in the colours of the pinboard:
//! an element in the accent, a pin orange, an area violet and a drawing in the pen's pink, each
//! with its numbered badge.

use image::{Rgb, RgbImage};

use crate::notes::{Area, Mark, Stroke};

const ACCENT: Rgb<u8> = Rgb([252, 196, 25]);
const PIN: Rgb<u8> = Rgb([255, 131, 43]);
const AREA: Rgb<u8> = Rgb([165, 110, 255]);
const INK: Rgb<u8> = Rgb([238, 83, 150]);
const BADGE_TEXT: Rgb<u8> = Rgb([22, 22, 22]);
const WHITE: Rgb<u8> = Rgb([255, 255, 255]);

fn colour(mark: &Mark) -> Rgb<u8> {
    match mark {
        Mark::Drawing(_) => INK,
        Mark::Box { element: Some(_), .. } => ACCENT,
        _ if mark.is_pin() => PIN,
        Mark::Box { .. } => AREA,
    }
}

/// Draws a mark whose share units land at `origin + unit * factor`. `k` scales the badge and
/// the lines, so they read the same in a picture of any size.
pub fn mark(canvas: &mut RgbImage, mark: &Mark, label: &str, origin: (f32, f32), factor: f32, k: f32) {
    let colour = colour(mark);
    let at = frame(mark.area(), origin, factor);
    if mark.is_pin() {
        badge(canvas, label, (at.x, at.y), 24.0 * k, colour, k);
        return;
    }
    if let Mark::Drawing(strokes) = mark {
        self::strokes(canvas, strokes, origin, factor, colour);
        badge(canvas, label, (at.x, at.y), 22.0 * k, colour, k);
        return;
    }
    fill(canvas, at.x, at.y, at.x + at.width, at.y + at.height, colour, 36.0 / 255.0);
    outline(canvas, at, 2.0 * k, colour);
    badge(canvas, label, (at.x, at.y), 22.0 * k, colour, k);
}

/// Where a box in share units lands, rounded to whole pixels as the older version did.
fn frame(area: Area, origin: (f32, f32), factor: f32) -> Area {
    let round = |v: f32| v.round();
    Area::new(round(origin.0 + area.x * factor), round(origin.1 + area.y * factor), round(area.width * factor), round(area.height * factor))
}

/// The pen keeps its width in share units, so a stroke grows with the picture like its box.
fn strokes(canvas: &mut RgbImage, strokes: &[Stroke], origin: (f32, f32), factor: f32, colour: Rgb<u8>) {
    let place = |[x, y]: [f32; 2]| (origin.0 + x * factor, origin.1 + y * factor);
    for stroke in strokes {
        let radius = (stroke.width * factor).max(1.0) / 2.0;
        let points: Vec<(f32, f32)> = stroke.points.iter().copied().map(place).collect();
        match points.as_slice() {
            [] => {}
            [only] => capsule(canvas, *only, *only, radius, colour),
            _ => points.windows(2).for_each(|pair| capsule(canvas, pair[0], pair[1], radius, colour)),
        }
    }
}

/// A disc with the label, or a pill of the same height for a label wider than the disc.
fn badge(canvas: &mut RgbImage, label: &str, at: (f32, f32), d: f32, colour: Rgb<u8>, k: f32) {
    let pixel = (d * 0.42 / GLYPH_HEIGHT as f32).max(1.0);
    let text = text_width(label) * pixel;
    let width = d.max(text + d * 0.5);
    let reach = (width - d) / 2.0;
    let (left, right) = ((at.0 - reach, at.1), (at.0 + reach, at.1));
    capsule(canvas, left, right, d / 2.0 + 2.0 * k, WHITE);
    capsule(canvas, left, right, d / 2.0, colour);
    write(canvas, label, (at.0 - text / 2.0, at.1 - GLYPH_HEIGHT as f32 * pixel / 2.0), pixel, BADGE_TEXT);
}

/// A pen line centred on the box's edge, as GDI draws one.
fn outline(canvas: &mut RgbImage, r: Area, width: f32, colour: Rgb<u8>) {
    let half = width / 2.0;
    let (left, top, right, bottom) = (r.x, r.y, r.x + r.width, r.y + r.height);
    fill(canvas, left - half, top - half, right + half, top + half, colour, 1.0);
    fill(canvas, left - half, bottom - half, right + half, bottom + half, colour, 1.0);
    fill(canvas, left - half, top + half, left + half, bottom - half, colour, 1.0);
    fill(canvas, right - half, top + half, right + half, bottom - half, colour, 1.0);
}

/// A rectangle with soft edges where it covers only part of a pixel.
fn fill(canvas: &mut RgbImage, x0: f32, y0: f32, x1: f32, y1: f32, colour: Rgb<u8>, alpha: f32) {
    let overlap = |p: i64, from: f32, to: f32| ((p + 1) as f32).min(to) - (p as f32).max(from);
    for y in (y0.floor() as i64)..(y1.ceil() as i64) {
        let cy = overlap(y, y0, y1);
        for x in (x0.floor() as i64)..(x1.ceil() as i64) {
            blend(canvas, x, y, colour, alpha * cy * overlap(x, x0, x1));
        }
    }
}

/// Every pixel within `radius` of the segment from `a` to `b`, which makes a round-capped line
/// and, from a point to itself, a disc.
fn capsule(canvas: &mut RgbImage, a: (f32, f32), b: (f32, f32), radius: f32, colour: Rgb<u8>) {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let length = dx * dx + dy * dy;
    let reach = radius + 1.0;
    let (left, right) = (a.0.min(b.0) - reach, a.0.max(b.0) + reach);
    let (top, bottom) = (a.1.min(b.1) - reach, a.1.max(b.1) + reach);
    for y in (top.floor() as i64)..=(bottom.ceil() as i64) {
        for x in (left.floor() as i64)..=(right.ceil() as i64) {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let t = if length == 0.0 { 0.0 } else { (((px - a.0) * dx + (py - a.1) * dy) / length).clamp(0.0, 1.0) };
            let (nx, ny) = (a.0 + t * dx - px, a.1 + t * dy - py);
            let coverage = (radius + 0.5 - (nx * nx + ny * ny).sqrt()).clamp(0.0, 1.0);
            blend(canvas, x, y, colour, coverage);
        }
    }
}

fn blend(canvas: &mut RgbImage, x: i64, y: i64, colour: Rgb<u8>, alpha: f32) {
    if alpha <= 0.0 || x < 0 || y < 0 || x >= i64::from(canvas.width()) || y >= i64::from(canvas.height()) {
        return;
    }
    let pixel = canvas.get_pixel_mut(x as u32, y as u32);
    for (old, new) in pixel.0.iter_mut().zip(colour.0) {
        *old = (f32::from(*old) + (f32::from(new) - f32::from(*old)) * alpha.min(1.0)).round() as u8;
    }
}

const GLYPH_HEIGHT: usize = 7;

// The digits and the small letters a badge's label can hold, five pixels wide.
const DIGITS: [[u8; GLYPH_HEIGHT]; 10] = [
    [0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110],
    [0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
    [0b01110, 0b10001, 0b00001, 0b00010, 0b00100, 0b01000, 0b11111],
    [0b11111, 0b00010, 0b00100, 0b00010, 0b00001, 0b10001, 0b01110],
    [0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010],
    [0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110],
    [0b00110, 0b01000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110],
    [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000],
    [0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110],
    [0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00010, 0b01100],
];

const LETTERS: [[u8; GLYPH_HEIGHT]; 26] = [
    [0b00000, 0b00000, 0b01110, 0b00001, 0b01111, 0b10001, 0b01111],
    [0b10000, 0b10000, 0b10110, 0b11001, 0b10001, 0b10001, 0b11110],
    [0b00000, 0b00000, 0b01110, 0b10000, 0b10000, 0b10001, 0b01110],
    [0b00001, 0b00001, 0b01101, 0b10011, 0b10001, 0b10001, 0b01111],
    [0b00000, 0b00000, 0b01110, 0b10001, 0b11111, 0b10000, 0b01110],
    [0b00110, 0b01001, 0b01000, 0b11100, 0b01000, 0b01000, 0b01000],
    [0b00000, 0b01111, 0b10001, 0b10001, 0b01111, 0b00001, 0b01110],
    [0b10000, 0b10000, 0b10110, 0b11001, 0b10001, 0b10001, 0b10001],
    [0b00100, 0b00000, 0b01100, 0b00100, 0b00100, 0b00100, 0b01110],
    [0b00010, 0b00000, 0b00110, 0b00010, 0b00010, 0b10010, 0b01100],
    [0b10000, 0b10000, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010],
    [0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
    [0b00000, 0b00000, 0b11010, 0b10101, 0b10101, 0b10001, 0b10001],
    [0b00000, 0b00000, 0b10110, 0b11001, 0b10001, 0b10001, 0b10001],
    [0b00000, 0b00000, 0b01110, 0b10001, 0b10001, 0b10001, 0b01110],
    [0b00000, 0b00000, 0b11110, 0b10001, 0b11110, 0b10000, 0b10000],
    [0b00000, 0b00000, 0b01101, 0b10011, 0b01111, 0b00001, 0b00001],
    [0b00000, 0b00000, 0b10110, 0b11001, 0b10000, 0b10000, 0b10000],
    [0b00000, 0b00000, 0b01110, 0b10000, 0b01110, 0b00001, 0b11110],
    [0b01000, 0b01000, 0b11100, 0b01000, 0b01000, 0b01001, 0b00110],
    [0b00000, 0b00000, 0b10001, 0b10001, 0b10001, 0b10011, 0b01101],
    [0b00000, 0b00000, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100],
    [0b00000, 0b00000, 0b10001, 0b10001, 0b10101, 0b10101, 0b01010],
    [0b00000, 0b00000, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001],
    [0b00000, 0b00000, 0b10001, 0b10001, 0b01111, 0b00001, 0b01110],
    [0b00000, 0b00000, 0b11111, 0b00010, 0b00100, 0b01000, 0b11111],
];

fn glyph(c: char) -> Option<&'static [u8; GLYPH_HEIGHT]> {
    match c {
        '0'..='9' => DIGITS.get(c as usize - '0' as usize),
        'a'..='z' => LETTERS.get(c as usize - 'a' as usize),
        _ => None,
    }
}

/// In glyph pixels: five for each character and one between two.
fn text_width(text: &str) -> f32 {
    let count = text.chars().count() as f32;
    (count * 6.0 - 1.0).max(0.0)
}

fn write(canvas: &mut RgbImage, text: &str, at: (f32, f32), pixel: f32, colour: Rgb<u8>) {
    for (i, c) in text.chars().enumerate() {
        let Some(rows) = glyph(c) else { continue };
        let left = at.0 + i as f32 * 6.0 * pixel;
        for (row, bits) in rows.iter().enumerate() {
            for column in 0..5 {
                if bits & (0b10000 >> column) != 0 {
                    let (x, y) = (left + column as f32 * pixel, at.1 + row as f32 * pixel);
                    fill(canvas, x, y, x + pixel, y + pixel, colour, 1.0);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::notes::Element;

    fn canvas() -> RgbImage {
        RgbImage::from_pixel(200, 120, Rgb([0, 0, 0]))
    }

    fn area(x: f32, y: f32, width: f32, height: f32) -> Mark {
        Mark::Box { area: Area::new(x, y, width, height), element: None }
    }

    #[test]
    fn each_kind_of_mark_has_its_colour() {
        let element = Element { role: "button".into(), name: String::new(), path: String::new(), shown: String::new(), own: String::new() };
        assert_eq!(colour(&Mark::pin(1.0, 1.0)), PIN);
        assert_eq!(colour(&area(1.0, 1.0, 5.0, 5.0)), AREA);
        assert_eq!(colour(&Mark::Box { area: Area::new(1.0, 1.0, 5.0, 5.0), element: Some(element) }), ACCENT);
        assert_eq!(colour(&Mark::Drawing(Vec::new())), INK);
    }

    #[test]
    fn an_area_gets_its_edge_a_light_fill_and_a_badge_at_its_corner() {
        let mut picture = canvas();
        mark(&mut picture, &area(60.0, 40.0, 100.0, 60.0), "1", (0.0, 0.0), 1.0, 1.0);
        assert_eq!(*picture.get_pixel(110, 40), AREA);
        assert_eq!(*picture.get_pixel(160, 70), AREA);
        let inside = picture.get_pixel(110, 70);
        assert!(inside.0[0] > 0 && inside.0[0] < 60, "the fill is faint: {inside:?}");
        assert_eq!(*picture.get_pixel(60 - 12, 40), WHITE, "the badge's ring");
        assert_eq!(*picture.get_pixel(10, 10), Rgb([0, 0, 0]));
    }

    #[test]
    fn a_pin_is_its_badge_alone() {
        let mut picture = canvas();
        mark(&mut picture, &Mark::pin(50.0, 50.0), "2", (0.0, 0.0), 1.0, 1.0);
        assert_eq!(*picture.get_pixel(50 - 9, 50), PIN);
        assert_eq!(*picture.get_pixel(50 - 13, 50), WHITE);
        assert_eq!(*picture.get_pixel(50 - 20, 50), Rgb([0, 0, 0]));
    }

    #[test]
    fn a_stroke_is_drawn_along_its_points_and_scales_with_the_picture() {
        let mut picture = canvas();
        let drawing = Mark::Drawing(vec![Stroke { width: 4.0, points: vec![[20.0, 20.0], [80.0, 20.0]] }]);
        mark(&mut picture, &drawing, "3", (0.0, 0.0), 2.0, 1.0);
        assert_eq!(*picture.get_pixel(100, 40), INK);
        assert_eq!(*picture.get_pixel(100, 43), INK);
        assert_eq!(*picture.get_pixel(100, 48), Rgb([0, 0, 0]));
    }

    #[test]
    fn the_origin_moves_a_mark_into_a_crop() {
        let mut picture = canvas();
        mark(&mut picture, &area(160.0, 140.0, 20.0, 20.0), "1", (-100.0, -100.0), 1.0, 1.0);
        assert_eq!(*picture.get_pixel(78, 40), AREA);
    }

    #[test]
    fn a_wide_label_gets_a_pill() {
        assert!(text_width("12b") > text_width("1"));
        let mut picture = canvas();
        badge(&mut picture, "12b", (100.0, 60.0), 22.0, PIN, 1.0);
        let wide = (0..200).filter(|&x| ![WHITE, Rgb([0, 0, 0])].contains(picture.get_pixel(x, 60))).count();
        assert!(wide > 22, "the pill is {wide} pixels wide");
    }

    #[test]
    fn every_digit_and_small_letter_has_a_glyph() {
        assert!(('0'..='9').chain('a'..='z').all(|c| glyph(c).is_some()));
        assert!(glyph('A').is_none());
    }
}
