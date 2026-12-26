//! The frames of one screen cast, read from PipeWire through GStreamer, which WebKitGTK brings
//! along on every desktop the panel runs on.

use std::os::fd::{IntoRawFd, OwnedFd};
use std::sync::{Arc, Mutex, PoisonError};

use gstreamer::prelude::*;
use gstreamer_app::{AppSink, AppSinkCallbacks};
use gstreamer_video::{VideoCropMeta, VideoInfo};
use knightsight_desk::Shot;
use knightsight_desk::geometry::Rect;

/// One frame as the desktop sent it, four bytes a pixel in BGRx order.
pub struct Frame {
    pub width: i32,
    pub height: i32,
    stride: usize,
    data: Vec<u8>,
    /// The part the desktop filled. GNOME sends a window in a frame as large as the monitor,
    /// with the window in the corner and the rest zeroed, and says where in a crop region.
    pub area: Rect,
}

impl Frame {
    fn of(sample: &gstreamer::Sample, window: bool) -> Option<Frame> {
        let info = VideoInfo::from_caps(sample.caps()?).ok()?;
        let buffer = sample.buffer()?;
        let map = buffer.map_readable().ok()?;
        let (width, height) = (info.width() as i32, info.height() as i32);
        let stride = usize::try_from(info.stride()[0]).ok()?;
        let data = map.as_slice().to_vec();
        let crop = buffer.meta::<VideoCropMeta>().map(|meta| {
            let (x, y, w, h) = meta.rect();
            Rect::new(x as i32, y as i32, w as i32, h as i32)
        });
        let area = crop.filter(|r| !r.is_empty()).or_else(|| window.then(|| filled(&data, stride, width, height)).flatten()).unwrap_or(Rect::new(0, 0, width, height));
        Some(Frame { width, height, stride, data, area })
    }

    /// The part of the frame inside `area`, as RGB.
    pub fn cut(&self, area: Rect) -> Shot {
        let r = area.intersect(Rect::new(0, 0, self.width, self.height));
        let mut pixels = Vec::with_capacity((r.width * r.height * 3) as usize);
        for y in r.y..r.bottom() {
            let row = &self.data[y as usize * self.stride..];
            for x in r.x..r.right() {
                let p = &row[x as usize * 4..x as usize * 4 + 4];
                pixels.extend([p[2], p[1], p[0]]);
            }
        }
        Shot { width: r.width as u32, height: r.height as u32, pixels }
    }
}

/// The smallest rectangle around every pixel that holds more than zero bytes. Around a window
/// GNOME leaves the frame zeroed, while the window and even the faintest part of its shadow
/// carry an alpha byte.
fn filled(data: &[u8], stride: usize, width: i32, height: i32) -> Option<Rect> {
    let (mut left, mut top, mut right, mut bottom) = (width, None, 0, 0);
    for y in 0..height {
        let row = &data[y as usize * stride..][..width as usize * 4];
        let Some(first) = row.chunks(4).position(|p| p.iter().any(|&b| b != 0)) else { continue };
        let last = row.chunks(4).rposition(|p| p.iter().any(|&b| b != 0)).unwrap_or(first);
        top.get_or_insert(y);
        bottom = y + 1;
        left = left.min(first as i32);
        right = right.max(last as i32 + 1);
    }
    top.map(|top| Rect::from_edges(left, top, right, bottom))
}

/// The cast's newest frame, kept while it runs.
pub struct Frames {
    pipeline: gstreamer::Pipeline,
    latest: Arc<Mutex<Option<gstreamer::Sample>>>,
    window: bool,
}

impl Frames {
    pub fn start(fd: OwnedFd, node: u32, window: bool) -> Result<Frames, String> {
        gstreamer::init().map_err(|e| e.to_string())?;
        // keepalive-time repeats the last frame, since a window that does not change sends none.
        let description = format!(
            "pipewiresrc fd={} path={node} always-copy=true keepalive-time=1000 do-timestamp=true ! videoconvert ! video/x-raw,format=BGRx ! appsink name=sink max-buffers=1 drop=true sync=false",
            fd.into_raw_fd()
        );
        let pipeline = gstreamer::parse::launch(&description).map_err(|e| e.to_string())?.downcast::<gstreamer::Pipeline>().map_err(|_| "not a pipeline".to_owned())?;
        let sink = pipeline.by_name("sink").and_then(|sink| sink.downcast::<AppSink>().ok()).ok_or("no sink")?;
        let latest = Arc::new(Mutex::new(None));
        let kept = Arc::clone(&latest);
        sink.set_callbacks(
            AppSinkCallbacks::builder()
                .new_sample(move |sink| {
                    let sample = sink.pull_sample().map_err(|_| gstreamer::FlowError::Eos)?;
                    *kept.lock().unwrap_or_else(PoisonError::into_inner) = Some(sample);
                    Ok(gstreamer::FlowSuccess::Ok)
                })
                .build(),
        );
        pipeline.set_state(gstreamer::State::Playing).map_err(|e| e.to_string())?;
        Ok(Frames { pipeline, latest, window })
    }

    /// The newest frame, `None` before the first one arrives.
    pub fn frame(&self) -> Option<Frame> {
        let sample = self.latest.lock().unwrap_or_else(PoisonError::into_inner).clone()?;
        Frame::of(&sample, self.window)
    }
}

impl Drop for Frames {
    fn drop(&mut self) {
        let _ = self.pipeline.set_state(gstreamer::State::Null);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(width: i32, height: i32, lit: &[(i32, i32)]) -> Vec<u8> {
        let mut data = vec![0; (width * height * 4) as usize];
        for &(x, y) in lit {
            data[((y * width + x) * 4 + 3) as usize] = 1;
        }
        data
    }

    #[test]
    fn the_filled_part_spans_every_pixel_with_a_byte_set() {
        let data = frame(8, 6, &[(2, 1), (5, 3), (3, 4)]);
        assert_eq!(filled(&data, 32, 8, 6), Some(Rect::new(2, 1, 4, 4)));
    }

    #[test]
    fn a_zeroed_frame_has_nothing_filled() {
        assert_eq!(filled(&frame(4, 4, &[]), 16, 4, 4), None);
    }

    #[test]
    fn a_cut_turns_bgrx_into_rgb() {
        let mut data = frame(2, 2, &[]);
        data[4..8].copy_from_slice(&[10, 20, 30, 0]);
        let frame = Frame { width: 2, height: 2, stride: 8, data, area: Rect::new(0, 0, 2, 2) };
        let shot = frame.cut(Rect::new(1, 0, 1, 1));
        assert_eq!((shot.width, shot.height, shot.pixels), (1, 1, vec![30, 20, 10]));
    }
}
