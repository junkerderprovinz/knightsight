//! Drawing into memory with tiny-skia, and text with cosmic-text.
//! The window system only ever gets the finished pixels.

use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError};

use cosmic_text::{Attrs, Buffer, Family, FontSystem, Metrics, Shaping, SwashCache, Wrap, fontdb};
use tiny_skia::{Color, FillRule, LineCap, LineJoin, Paint, Path, PathBuilder, Pixmap, Rect, Stroke, StrokeDash, Transform};

use crate::canvas::{self, Align, Area, Weight, right_to_left};

/// Noto Sans from the top of the line to the baseline and down to the line's end, in ems.
const ASCENT: f32 = 1.069;
const LINE: f32 = 1.362;

/// What draws the text: Noto Sans from the program itself, and the system's fonts once a text
/// needs letters it lacks, because reading those takes a moment.
struct Faces {
    fonts: FontSystem,
    glyphs: SwashCache,
    whole: bool,
}

impl Faces {
    fn new() -> Faces {
        let mut db = fontdb::Database::new();
        for weight in [Weight::Regular, Weight::SemiBold, Weight::Bold] {
            db.load_font_data(weight.face().to_vec());
        }
        Faces { fonts: FontSystem::new_with_locale_and_db(locale(), db), glyphs: SwashCache::new(), whole: false }
    }

    fn shape(&mut self, text: &str, font: &Font) -> Buffer {
        let mut line = self.try_shape(text, font);
        if !self.whole && line.layout_runs().flat_map(|run| run.glyphs).any(|glyph| glyph.glyph_id == 0) {
            self.fonts.db_mut().load_system_fonts();
            self.whole = true;
            line = self.try_shape(text, font);
        }
        line
    }

    fn try_shape(&mut self, text: &str, font: &Font) -> Buffer {
        let mut line = Buffer::new(&mut self.fonts, Metrics::new(font.size, font.size * LINE));
        line.set_wrap(Wrap::None);
        let attrs = Attrs::new().family(Family::Name("Noto Sans")).weight(font.weight);
        line.set_text(text, &attrs, Shaping::Advanced, None);
        line.shape_until_scroll(&mut self.fonts, false);
        line
    }

    fn width(&mut self, text: &str, font: &Font) -> f32 {
        self.shape(text, font).layout_runs().map(|run| run.line_w).fold(0.0, f32::max)
    }
}

// The font lists know Japanese as "ja" alone and Chinese by its region.
fn locale() -> String {
    let locale = sys_locale::get_locale().unwrap_or_default().replace("-Hant", "");
    if locale.starts_with("ja") { "ja".to_owned() } else { locale }
}

fn faces() -> MutexGuard<'static, Faces> {
    static FACES: LazyLock<Mutex<Faces>> = LazyLock::new(|| Mutex::new(Faces::new()));
    FACES.lock().unwrap_or_else(PoisonError::into_inner)
}

pub struct Font {
    size: f32,
    weight: fontdb::Weight,
}

impl Font {
    pub fn new(size: f32, weight: Weight) -> Option<Font> {
        let weight = match weight {
            Weight::Regular => fontdb::Weight::NORMAL,
            Weight::SemiBold => fontdb::Weight::SEMIBOLD,
            Weight::Bold => fontdb::Weight::BOLD,
        };
        Some(Font { size, weight })
    }
}

/// A premultiplied RGBA picture.
pub struct Canvas {
    pixmap: Pixmap,
    transform: Transform,
    pub width: i32,
    pub height: i32,
}

fn paint(argb: u32) -> Paint<'static> {
    let [a, r, g, b] = argb.to_be_bytes();
    let mut paint = Paint { anti_alias: true, ..Paint::default() };
    paint.set_color_rgba8(r, g, b, a);
    paint
}

fn rounded(r: Area, radius: f32) -> Option<Path> {
    let radius = radius.min(r.width / 2.0).min(r.height / 2.0).max(0.0);
    // The control points of a cubic that bends like a quarter circle.
    let c = radius * (1.0 - 0.552_284_8);
    let (left, top, right, bottom) = (r.x, r.y, r.x + r.width, r.y + r.height);
    let mut path = PathBuilder::new();
    path.move_to(left + radius, top);
    path.line_to(right - radius, top);
    path.cubic_to(right - c, top, right, top + c, right, top + radius);
    path.line_to(right, bottom - radius);
    path.cubic_to(right, bottom - c, right - c, bottom, right - radius, bottom);
    path.line_to(left + radius, bottom);
    path.cubic_to(left + c, bottom, left, bottom - c, left, bottom - radius);
    path.line_to(left, top + radius);
    path.cubic_to(left, top + c, left + c, top, left + radius, top);
    path.close();
    path.finish()
}

fn polygon(points: &[(f32, f32)], closed: bool) -> Option<Path> {
    let (&(x, y), rest) = points.split_first()?;
    let mut path = PathBuilder::new();
    path.move_to(x, y);
    for &(x, y) in rest {
        path.line_to(x, y);
    }
    if closed {
        path.close();
    }
    path.finish()
}

fn stroke(width: f32, round: bool) -> Stroke {
    let (line_cap, line_join) = if round { (LineCap::Round, LineJoin::Round) } else { (LineCap::Butt, LineJoin::Miter) };
    Stroke { width, line_cap, line_join, ..Stroke::default() }
}

impl Canvas {
    pub fn new(width: i32, height: i32) -> Option<Canvas> {
        if width <= 0 || height <= 0 {
            return None;
        }
        Some(Canvas { pixmap: Pixmap::new(width as u32, height as u32)?, transform: Transform::identity(), width, height })
    }

    pub fn clear(&mut self, argb: u32) {
        let [a, r, g, b] = argb.to_be_bytes();
        self.pixmap.fill(Color::from_rgba8(r, g, b, a));
    }

    /// Moves everything drawn after by this much, so callers can draw in screen pixels.
    pub fn shift(&mut self, dx: f32, dy: f32) {
        self.transform = self.transform.pre_translate(dx, dy);
    }

    /// Lays the blurred shadow of this box over what is drawn so far.
    pub fn shade(&mut self, r: Area, deviation: f32, opacity: f32) {
        let r = r.moved(self.transform.tx, self.transform.ty);
        canvas::shade(self.pixmap.data_mut(), self.width as usize, r, deviation, opacity);
    }

    fn fill(&mut self, path: Option<Path>, argb: u32, rule: FillRule) {
        if let Some(path) = path {
            self.pixmap.fill_path(&path, &paint(argb), rule, self.transform, None);
        }
    }

    fn outline(&mut self, path: Option<Path>, argb: u32, stroke: &Stroke) {
        if let Some(path) = path {
            self.pixmap.stroke_path(&path, &paint(argb), stroke, self.transform, None);
        }
    }

    pub fn fill_rect(&mut self, r: Area, argb: u32) {
        self.fill(Rect::from_xywh(r.x, r.y, r.width, r.height).map(PathBuilder::from_rect), argb, FillRule::Winding);
    }

    pub fn stroke_rect(&mut self, r: Area, argb: u32, width: f32) {
        self.outline(Rect::from_xywh(r.x, r.y, r.width, r.height).map(PathBuilder::from_rect), argb, &stroke(width, false));
    }

    pub fn fill_round(&mut self, r: Area, radius: f32, argb: u32) {
        self.fill(rounded(r, radius), argb, FillRule::Winding);
    }

    pub fn stroke_round(&mut self, r: Area, radius: f32, argb: u32, width: f32, dashed: bool) {
        let mut line = stroke(width, false);
        if dashed {
            line.dash = StrokeDash::new(vec![3.0 * width, 3.0 * width], 0.0);
        }
        self.outline(rounded(r, radius), argb, &line);
    }

    pub fn fill_circle(&mut self, (cx, cy): (f32, f32), radius: f32, argb: u32) {
        self.fill(PathBuilder::from_circle(cx, cy, radius), argb, FillRule::Winding);
    }

    pub fn stroke_circle(&mut self, (cx, cy): (f32, f32), radius: f32, argb: u32, width: f32) {
        self.outline(PathBuilder::from_circle(cx, cy, radius), argb, &stroke(width, false));
    }

    pub fn fill_polygon(&mut self, points: &[(f32, f32)], argb: u32) {
        self.fill(polygon(points, true), argb, FillRule::EvenOdd);
    }

    pub fn stroke_polygon(&mut self, points: &[(f32, f32)], argb: u32, width: f32) {
        self.outline(polygon(points, true), argb, &stroke(width, true));
    }

    /// An open line with round ends and joins, or a dot for a single point.
    pub fn line(&mut self, points: &[(f32, f32)], argb: u32, width: f32) {
        match points {
            [] => {}
            [only] => self.fill_circle(*only, width / 2.0, argb),
            _ => self.outline(polygon(points, false), argb, &stroke(width, true)),
        }
    }

    pub fn text(&mut self, text: &str, font: &Font, argb: u32, r: Area, align: Align) {
        let faces = &mut *faces();
        let mut shown = text.to_owned();
        if faces.width(&shown, font) > r.width {
            while !shown.is_empty() && faces.width(&format!("{shown}…"), font) > r.width {
                shown.pop();
            }
            shown.push('…');
        }
        let line = faces.shape(&shown, font);
        let baseline = r.y + (r.height - font.size * LINE) / 2.0 + font.size * ASCENT + self.transform.ty;
        for run in line.layout_runs() {
            let left = match align {
                Align::Start if right_to_left(text) => r.x + r.width - run.line_w,
                Align::Start => r.x,
                Align::Centre => r.x + (r.width - run.line_w) / 2.0,
            };
            for glyph in run.glyphs {
                let glyph = glyph.physical((left + self.transform.tx, baseline.round()), 1.0);
                faces.glyphs.with_pixels(&mut faces.fonts, glyph.cache_key, cosmic_text::Color(argb), |x, y, colour| {
                    self.blend(glyph.x + x, glyph.y + y, colour, argb >> 24);
                });
            }
        }
    }

    // Lays one pixel of a glyph over the picture, source over.
    fn blend(&mut self, x: i32, y: i32, colour: cosmic_text::Color, opacity: u32) {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return;
        }
        let alpha = u32::from(colour.a()) * opacity / 255;
        let at = 4 * (y * self.width + x) as usize;
        let pixel = &mut self.pixmap.data_mut()[at..at + 4];
        for (channel, value) in pixel.iter_mut().zip([colour.r(), colour.g(), colour.b(), 255]) {
            *channel = (u32::from(value) * alpha / 255 + u32::from(*channel) * (255 - alpha) / 255) as u8;
        }
    }

    /// The width and height the text takes on one line.
    pub fn measure(&self, text: &str, font: &Font) -> (f32, f32) {
        (faces().width(text, font), font.size * LINE)
    }

    /// The pixels as they lie in memory: red, green, blue and alpha, premultiplied.
    #[cfg(target_os = "macos")]
    pub fn rgba(&self) -> &[u8] {
        self.pixmap.data()
    }

    /// The pixels as 32-bit X images hold them, least significant byte first: blue, green, red
    /// and alpha, premultiplied, with every value scaled by `alpha` on the way.
    #[cfg(target_os = "linux")]
    pub fn bgra(&self, alpha: u8) -> Vec<u8> {
        let scale = |v: u8| (u32::from(v) * u32::from(alpha) / 255) as u8;
        self.pixmap.data().as_chunks::<4>().0.iter().flat_map(|&[r, g, b, a]| [scale(b), scale(g), scale(r), scale(a)]).collect()
    }

    /// The premultiplied pixel at this spot as ARGB.
    #[cfg(test)]
    pub fn pixel(&mut self, x: i32, y: i32) -> u32 {
        let p = self.pixmap.pixel(x as u32, y as u32).expect("the spot lies on the canvas");
        u32::from_be_bytes([p.alpha(), p.red(), p.green(), p.blue()])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inked(text: &str, align: Align) -> (i32, i32) {
        let mut canvas = Canvas::new(300, 40).unwrap();
        let font = Font::new(16.0, Weight::Regular).unwrap();
        canvas.text(text, &font, 0xff00_0000, Area::new(0.0, 0.0, 300.0, 40.0), align);
        let columns: Vec<i32> = (0..300).filter(|&x| (0..40).any(|y| canvas.pixel(x, y) != 0)).collect();
        (*columns.first().unwrap(), *columns.last().unwrap())
    }

    #[test]
    fn a_text_starts_at_the_edge_it_is_read_from() {
        let (left, right) = inked("Clicking", Align::Start);
        assert!(left < 4 && right < 100, "{left} to {right}");
        let (left, right) = inked("לחיצה", Align::Start);
        assert!(left > 200 && right > 295, "{left} to {right}");
        let (left, right) = inked("Clicking", Align::Centre);
        assert!((left - (299 - right)).abs() < 3, "{left} to {right}");
    }

    #[test]
    fn a_text_that_runs_out_of_room_ends_in_an_ellipsis() {
        let font = Font::new(16.0, Weight::Regular).unwrap();
        let canvas = Canvas::new(1, 1).unwrap();
        let (whole, height) = canvas.measure("Clicking and typing", &font);
        assert!(whole > 100.0 && (height - 21.8).abs() < 0.1, "{whole} by {height}");
        let mut canvas = Canvas::new(300, 40).unwrap();
        canvas.text("Clicking and typing", &font, 0xff00_0000, Area::new(0.0, 0.0, 60.0, 40.0), Align::Start);
        assert!((60..300).all(|x| (0..40).all(|y| canvas.pixel(x, y) == 0)));
    }
}
