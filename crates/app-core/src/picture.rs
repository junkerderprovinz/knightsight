//! Pictures of the share as RGB images: PNG in and out, scaling and the panel's preview.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use image::codecs::png::PngEncoder;
use image::imageops::{self, FilterType};
use image::{ExtendedColorType, ImageEncoder, ImageFormat, RgbImage};

pub fn png(picture: &RgbImage) -> Vec<u8> {
    let mut png = Vec::new();
    PngEncoder::new(&mut png)
        .write_image(picture.as_raw(), picture.width(), picture.height(), ExtendedColorType::Rgb8)
        .expect("encoding into memory does not fail");
    png
}

/// A picture from rows of RGB pixels, `None` when they do not fill it.
pub fn from_rgb(width: u32, height: u32, pixels: Vec<u8>) -> Option<RgbImage> {
    RgbImage::from_raw(width, height, pixels)
}

pub fn read(png: &[u8]) -> Option<RgbImage> {
    image::load_from_memory_with_format(png, ImageFormat::Png).ok().map(|picture| picture.to_rgb8())
}

/// The picture at another size, unless it already has it.
pub fn resized(picture: &RgbImage, width: u32, height: u32) -> RgbImage {
    if picture.dimensions() == (width, height) {
        return picture.clone();
    }
    imageops::resize(picture, width.max(1), height.max(1), FilterType::CatmullRom)
}

/// The picture shrunk to fit into a box of this size, as a URL the page can show.
pub fn preview(picture: &RgbImage, most_width: u32, most_height: u32) -> String {
    let fit = (f64::from(most_width) / f64::from(picture.width())).min(f64::from(most_height) / f64::from(picture.height())).min(1.0);
    let side = |length: u32| ((f64::from(length) * fit) as u32).max(1);
    let small = resized(picture, side(picture.width()), side(picture.height()));
    format!("data:image/png;base64,{}", STANDARD.encode(png(&small)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgb;

    #[test]
    fn a_picture_survives_png() {
        let mut picture = RgbImage::from_pixel(3, 2, Rgb([10, 20, 30]));
        picture.put_pixel(2, 1, Rgb([200, 0, 0]));
        assert_eq!(read(&png(&picture)), Some(picture));
    }

    #[test]
    fn rows_of_pixels_make_a_picture_only_when_they_fill_it() {
        assert_eq!(from_rgb(2, 1, vec![1, 2, 3, 4, 5, 6]).unwrap().get_pixel(1, 0), &Rgb([4, 5, 6]));
        assert_eq!(from_rgb(2, 2, vec![1, 2, 3]), None);
    }

    #[test]
    fn the_preview_keeps_the_proportions_and_never_grows() {
        let wide = RgbImage::new(1600, 900);
        let url = preview(&wide, 320, 320);
        let small = read(&STANDARD.decode(url.strip_prefix("data:image/png;base64,").unwrap()).unwrap()).unwrap();
        assert_eq!(small.dimensions(), (320, 180));
        let tiny = RgbImage::new(40, 30);
        let url = preview(&tiny, 320, 320);
        let same = read(&STANDARD.decode(url.strip_prefix("data:image/png;base64,").unwrap()).unwrap()).unwrap();
        assert_eq!(same.dimensions(), (40, 30));
    }
}
