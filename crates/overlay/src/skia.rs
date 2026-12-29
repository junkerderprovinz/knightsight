//! Drawing into memory with tiny-skia, and text with the system's sans face through fontdue.
//! The window system only ever gets the finished pixels.

use std::sync::OnceLock;

use fontdue::FontSettings;
use tiny_skia::{Color, FillRule, LineCap, LineJoin, Paint, Path, PathBuilder, Pixmap, Rect, Stroke, StrokeDash, Transform};

use crate::canvas::{Align, Area};

/// The faces fontconfig picks for these names, the house face first.
#[cfg(target_os = "linux")]
fn face(semibold: bool) -> Option<&'static fontdue::Font> {
    static FACES: [OnceLock<Option<fontdue::Font>>; 2] = [OnceLock::new(), OnceLock::new()];
    let names: &[&str] = if semibold { &["Noto Sans:style=SemiBold", "sans-serif:bold"] } else { &["Noto Sans:style=Regular", "sans-serif"] };
    FACES[usize::from(semibold)].get_or_init(|| names.iter().find_map(|name| load(name))).as_ref()
}

#[cfg(target_os = "linux")]
fn load(name: &str) -> Option<fontdue::Font> {
    let found = std::process::Command::new("fc-match").args(["-f", "%{file}\n%{index}", name]).output().ok()?;
    let found = String::from_utf8(found.stdout).ok()?;
    let (file, index) = found.split_once('\n')?;
    let bytes = std::fs::read(file).ok()?;
    fontdue::Font::from_bytes(bytes, FontSettings { collection_index: index.trim().parse().unwrap_or(0), ..FontSettings::default() }).ok()
}

/// Helvetica Neue, which every Mac has in its system fonts, or Arial where a face cannot be
/// found by its name. The system face itself comes as a variable font, whose heavier weights
/// fontdue cannot reach.
#[cfg(target_os = "macos")]
fn face(semibold: bool) -> Option<&'static fontdue::Font> {
    static FACES: [OnceLock<Option<fontdue::Font>>; 2] = [OnceLock::new(), OnceLock::new()];
    let wanted: &[(&str, Option<&str>)] = if semibold {
        &[("HelveticaNeue.ttc", Some("HelveticaNeue-Medium")), ("Helvetica.ttc", Some("Helvetica-Bold")), ("Supplemental/Arial Bold.ttf", None)]
    } else {
        &[("HelveticaNeue.ttc", Some("HelveticaNeue")), ("Helvetica.ttc", Some("Helvetica")), ("Supplemental/Arial.ttf", None)]
    };
    FACES[usize::from(semibold)].get_or_init(|| wanted.iter().find_map(|&(file, name)| load(file, name))).as_ref()
}

/// The face with this PostScript name from one of the system's font files, or its first face.
#[cfg(target_os = "macos")]
fn load(file: &str, postscript: Option<&str>) -> Option<fontdue::Font> {
    let bytes = std::fs::read(format!("/System/Library/Fonts/{file}")).ok()?;
    // Apple's faces may carry their names in the Mac's own records only, which hold a
    // PostScript name in plain ASCII.
    let named = |face: ttf_parser::Face| {
        face.names().into_iter().filter(|name| name.name_id == ttf_parser::name_id::POST_SCRIPT_NAME).any(|name| {
            let ascii = name.platform_id == ttf_parser::PlatformId::Macintosh && std::str::from_utf8(name.name).ok() == postscript;
            ascii || name.to_string().as_deref() == postscript
        })
    };
    let index = match postscript {
        Some(_) => (0..ttf_parser::fonts_in_collection(&bytes).unwrap_or(1)).find(|&index| ttf_parser::Face::parse(&bytes, index).is_ok_and(named))?,
        None => 0,
    };
    fontdue::Font::from_bytes(bytes, FontSettings { collection_index: index, ..FontSettings::default() }).ok()
}

pub struct Font {
    face: &'static fontdue::Font,
    size: f32,
}

impl Font {
    pub fn new(size: f32, semibold: bool) -> Option<Font> {
        Some(Font { face: face(semibold)?, size })
    }

    fn width(&self, text: &str) -> f32 {
        text.chars().map(|c| self.face.metrics(c, self.size).advance_width).sum()
    }

    /// From the top of the line to the baseline, and the line's height.
    fn line(&self) -> (f32, f32) {
        self.face.horizontal_line_metrics(self.size).map_or((self.size, self.size * 1.2), |m| (m.ascent, m.ascent - m.descent))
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
        let mut shown = text.to_owned();
        if font.width(&shown) > r.width {
            while !shown.is_empty() && font.width(&shown) + font.width("…") > r.width {
                shown.pop();
            }
            shown.push('…');
        }
        let (ascent, height) = font.line();
        let width = font.width(&shown);
        let left = match align {
            Align::Left => r.x,
            Align::Centre => r.x + (r.width - width) / 2.0,
        };
        let baseline = r.y + (r.height - height) / 2.0 + ascent;
        let (mut pen, baseline) = (left + self.transform.tx, baseline + self.transform.ty);
        for c in shown.chars() {
            let (metrics, coverage) = font.face.rasterize(c, font.size);
            let x = (pen + metrics.xmin as f32).round() as i32;
            let y = (baseline - metrics.height as f32 - metrics.ymin as f32).round() as i32;
            self.blend(&coverage, metrics.width, x, y, argb);
            pen += metrics.advance_width;
        }
    }

    // Lays the glyph's coverage over the picture in the colour, source over.
    fn blend(&mut self, coverage: &[u8], width: usize, x: i32, y: i32, argb: u32) {
        let [a, r, g, b] = argb.to_be_bytes();
        let (w, h) = (self.width, self.height);
        let data = self.pixmap.data_mut();
        for (i, &cover) in coverage.iter().enumerate() {
            let (px, py) = (x + (i % width.max(1)) as i32, y + (i / width.max(1)) as i32);
            if cover == 0 || px < 0 || py < 0 || px >= w || py >= h {
                continue;
            }
            let alpha = u32::from(cover) * u32::from(a) / 255;
            let at = 4 * (py * w + px) as usize;
            for (channel, value) in [r, g, b, 255].into_iter().enumerate() {
                let src = u32::from(value) * alpha / 255;
                let dst = u32::from(data[at + channel]);
                data[at + channel] = (src + dst * (255 - alpha) / 255) as u8;
            }
        }
    }

    /// The width and height the text takes on one line.
    pub fn measure(&self, text: &str, font: &Font) -> (f32, f32) {
        (font.width(text), font.line().1)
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
