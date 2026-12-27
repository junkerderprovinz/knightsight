//! Pictures laid over a still of the screen, for where nothing below can show through: the
//! pinboard without a compositor on X11 and everywhere on Wayland, and the region picker.

use knightsight_desk::Shot;

use crate::Rect;

/// How much of the screen shows through where the region picker dims it, out of 255.
const DIMMED: u32 = 153;

/// The premultiplied picture laid over a still of what lies below it.
pub fn over(bgra: &[u8], still: &Shot) -> Vec<u8> {
    bgra.as_chunks::<4>()
        .0
        .iter()
        .zip(still.pixels.as_chunks::<3>().0)
        .flat_map(|(&[b, g, r, a], &[sr, sg, sb])| {
            let under = |top: u8, below: u8| (u32::from(top) + u32::from(below) * (255 - u32::from(a)) / 255) as u8;
            [under(b, sb), under(g, sg), under(r, sr), 255]
        })
        .collect()
}

/// The part `r` of the still, dimmed outside the selection, which gets a white edge.
pub fn dimmed(still: &Shot, r: Rect, selection: Rect) -> Vec<u8> {
    let inner = Rect::new(selection.x + 2, selection.y + 2, selection.width - 4, selection.height - 4);
    let mut out = Vec::with_capacity((r.width * r.height * 4) as usize);
    for y in r.y..r.bottom() {
        for x in r.x..r.right() {
            let i = 3 * (y as usize * still.width as usize + x as usize);
            let [red, green, blue] = [still.pixels[i], still.pixels[i + 1], still.pixels[i + 2]];
            let pixel = if !selection.contains(x, y) {
                let dim = |v: u8| (u32::from(v) * (255 - DIMMED) / 255) as u8;
                [dim(blue), dim(green), dim(red)]
            } else if inner.contains(x, y) {
                [blue, green, red]
            } else {
                [255, 255, 255]
            };
            out.extend([pixel[0], pixel[1], pixel[2], 255]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_over_the_still_lets_it_through_where_it_is_clear() {
        let still = Shot { width: 2, height: 1, pixels: vec![10, 20, 30, 10, 20, 30] };
        let out = over(&[0, 0, 0, 0, 255, 0, 0, 255], &still);
        assert_eq!(out, [30, 20, 10, 255, 255, 0, 0, 255]);
    }

    #[test]
    fn the_region_picker_dims_all_but_the_selection_and_edges_it_in_white() {
        let still = Shot { width: 10, height: 10, pixels: vec![200; 300] };
        let out = dimmed(&still, Rect::new(0, 0, 10, 10), Rect::new(2, 2, 6, 6));
        let at = |x: usize, y: usize| out[4 * (y * 10 + x)];
        assert_eq!(at(0, 0), 80);
        assert_eq!(at(2, 2), 255);
        assert_eq!(at(5, 5), 200);
    }
}
