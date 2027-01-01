//! Pictures through ScreenCaptureKit, which renders only the windows it is asked for: a shared
//! window comes out whole even while something lies on top of it, and a region without
//! KnightSight's own windows. macOS 13 has no screenshot call there yet and gets the window
//! server's own picture instead.

use std::ffi::c_void;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::AnyClass;
use objc2::AllocAnyThread;
use objc2_core_foundation::{CFRetained, CGPoint, CGRect, CGSize};
use objc2_core_graphics::{CGBitmapContextCreate, CGColorSpace, CGContext, CGDirectDisplayID, CGImage, CGImageAlphaInfo, CGInterpolationQuality, CGWindowImageOption, CGWindowListOption};
use objc2_foundation::{NSArray, NSError};
use objc2_screen_capture_kit::{SCContentFilter, SCDisplay, SCScreenshotManager, SCShareableContent, SCStreamConfiguration, SCWindow};

use super::rules::WindowInfo;
use super::windows::{self, cg_rect, display_bounds, display_for, own_pid};
use crate::geometry::Rect;
use crate::{Refusal, Shot};

/// How long the system may take to answer. A busy Mac needs several seconds.
const WAIT: Duration = Duration::from_secs(10);

/// Whether this macOS takes single pictures through ScreenCaptureKit, which it does from 14 on.
pub fn has_screenshots() -> bool {
    AnyClass::get(c"SCScreenshotManager").is_some()
}

fn cannot() -> Refusal {
    Refusal::new("The share cannot be captured right now.")
}

/// The shared window with the menus and sheets it has open.
pub fn window(shared: &WindowInfo, popups: &[u32], density: f64) -> Result<Shot, Refusal> {
    let area = shared.bounds;
    if !has_screenshots() {
        #[allow(deprecated)]
        let image = objc2_core_graphics::CGWindowListCreateImage(CGRect::new(CGPoint::new(0.0, 0.0), CGSize::new(0.0, 0.0)), CGWindowListOption::OptionIncludingWindow, shared.id, CGWindowImageOption::BoundsIgnoreFraming | CGWindowImageOption::BestResolution);
        let image = image.ok_or_else(cannot)?;
        return lay(&image, area, area, density);
    }
    let (content, display) = screen(display_for(area))?;
    let windows = unsafe { content.windows() };
    let included: Vec<Retained<SCWindow>> = windows.iter().filter(|w| unsafe { w.windowID() } == shared.id || popups.contains(&unsafe { w.windowID() })).collect();
    if !included.iter().any(|w| unsafe { w.windowID() } == shared.id) {
        return Err(Refusal::new("The shared window cannot be captured right now."));
    }
    let filter = unsafe { SCContentFilter::initWithDisplay_includingWindows(SCContentFilter::alloc(), &display, &NSArray::from_retained_slice(&included)) };
    grab(&filter, &display, area, density)
}

/// Whatever shows in the region, without KnightSight's own windows.
pub fn region(area: Rect, density: f64) -> Result<Shot, Refusal> {
    if !has_screenshots() {
        #[allow(deprecated)]
        let image = objc2_core_graphics::CGWindowListCreateImage(cg_rect(area), CGWindowListOption::OptionOnScreenOnly, 0, CGWindowImageOption::BestResolution);
        let image = image.ok_or_else(cannot)?;
        return lay(&image, area, area, density);
    }
    let (content, display) = screen(display_for(area))?;
    let windows = unsafe { content.windows() };
    let own: Vec<Retained<SCWindow>> = windows.iter().filter(|w| unsafe { w.owningApplication() }.is_some_and(|app| unsafe { app.processID() } == own_pid())).collect();
    let filter = unsafe { SCContentFilter::initWithDisplay_excludingWindows(SCContentFilter::alloc(), &display, &NSArray::from_retained_slice(&own)) };
    grab(&filter, &display, area, density)
}

fn shareable() -> Result<Retained<SCShareableContent>, Refusal> {
    let (found, wait) = mpsc::channel();
    let handler = RcBlock::new(move |content: *mut SCShareableContent, _: *mut NSError| {
        let _ = found.send(unsafe { Retained::retain(content) });
    });
    unsafe { SCShareableContent::getShareableContentExcludingDesktopWindows_onScreenWindowsOnly_completionHandler(false, true, &handler) };
    allowed(wait.recv_timeout(WAIT))
}

/// The system answers with nothing when KnightSight may not record the screen.
fn allowed<T>(answer: Result<Option<T>, RecvTimeoutError>) -> Result<T, Refusal> {
    answer.map_err(|_| cannot())?.ok_or_else(|| Refusal::new("KnightSight is not allowed to record the screen yet. The person at the Mac can turn it on in System Settings under Privacy & Security, Screen Recording."))
}

/// What can be captured, and this display in it. A display that was just added takes a moment to
/// be listed.
pub fn screen(id: CGDirectDisplayID) -> Result<(Retained<SCShareableContent>, Retained<SCDisplay>), Refusal> {
    let until = Instant::now() + WAIT;
    loop {
        let content = shareable()?;
        if let Some(display) = unsafe { content.displays() }.iter().find(|d| unsafe { d.displayID() } == id) {
            return Ok((content, display));
        }
        if Instant::now() > until {
            return Err(Refusal::new("The share lies on no screen right now."));
        }
        thread::sleep(Duration::from_millis(100));
    }
}

/// Takes the part of the area that lies on the display. Whatever reaches onto another display
/// stays blank.
fn grab(filter: &SCContentFilter, display: &SCDisplay, area: Rect, density: f64) -> Result<Shot, Refusal> {
    let id = unsafe { display.displayID() };
    let bounds = display_bounds(id);
    let visible = area.intersect(bounds);
    if visible.is_empty() {
        return Err(Refusal::new("The share lies on no screen right now."));
    }
    let config = unsafe { SCStreamConfiguration::new() };
    let source = Rect { x: visible.x - bounds.x, y: visible.y - bounds.y, ..visible };
    let pixels = |points: i32| (f64::from(points) * windows::density(id)).round() as usize;
    unsafe {
        config.setSourceRect(cg_rect(source));
        config.setWidth(pixels(visible.width));
        config.setHeight(pixels(visible.height));
        config.setShowsCursor(false);
    }
    let (taken, wait) = mpsc::channel();
    let handler = RcBlock::new(move |image: *mut CGImage, _: *mut NSError| {
        let image = std::ptr::NonNull::new(image).map(|image| unsafe { CFRetained::retain(image) });
        let _ = taken.send(image);
    });
    unsafe { SCScreenshotManager::captureImageWithFilter_configuration_completionHandler(filter, &config, Some(&handler)) };
    let image = wait.recv_timeout(WAIT).ok().flatten().ok_or_else(cannot)?;
    lay(&image, area, visible, density)
}

/// Lays the picture of `visible` into one of the whole area at `density` pixels per point.
fn lay(image: &CGImage, area: Rect, visible: Rect, density: f64) -> Result<Shot, Refusal> {
    let size = |points: i32| (f64::from(points) * density).round().max(1.0) as usize;
    let (width, height) = (size(area.width), size(area.height));
    let mut rgba = vec![0u8; width * height * 4];
    let space = CGColorSpace::new_device_rgb();
    let context = unsafe { CGBitmapContextCreate(rgba.as_mut_ptr().cast::<c_void>(), width, height, 8, width * 4, space.as_deref(), CGImageAlphaInfo::PremultipliedLast.0) }.ok_or_else(cannot)?;
    CGContext::set_interpolation_quality(Some(&context), CGInterpolationQuality::High);
    // The context counts from the bottom left corner.
    let at = CGRect::new(
        CGPoint::new(f64::from(visible.x - area.x) * density, f64::from(area.bottom() - visible.bottom()) * density),
        CGSize::new(f64::from(visible.width) * density, f64::from(visible.height) * density),
    );
    CGContext::draw_image(Some(&context), at, Some(image));
    drop(context);
    let pixels = rgba.as_chunks::<4>().0.iter().flat_map(|&[r, g, b, _]| [r, g, b]).collect();
    Ok(Shot { width: width as u32, height: height as u32, pixels })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slow_answer_is_not_taken_for_a_missing_permission() {
        assert_eq!(allowed::<()>(Err(RecvTimeoutError::Timeout)), Err(cannot()));
        assert!(allowed::<()>(Ok(None)).unwrap_err().to_string().contains("not allowed to record the screen"));
        assert_eq!(allowed(Ok(Some(1))), Ok(1));
    }
}
