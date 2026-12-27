//! The overlay's windows: borderless and clear, on every desktop and out of the window cycle.
//! Each shows a finished picture as its layer's contents, or a plain colour.

use std::ffi::c_void;

use objc2::rc::Retained;
use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{NSBackingStoreType, NSColor, NSEvent, NSResponder, NSScreen, NSView, NSWindow, NSWindowCollectionBehavior, NSWindowOrderingMode, NSWindowStyleMask};
use objc2_core_foundation::{CGFloat, CGPoint, CGRect, CGSize};
use objc2_core_graphics::{CGBitmapContextCreate, CGBitmapContextCreateImage, CGColorSpace, CGImageAlphaInfo};
use objc2_foundation::NSObject;
use objc2_quartz_core::{CALayer, CATransaction};

use crate::Rect;
use crate::colour::Rgb;
use crate::skia::Canvas;

/// The level of windows that float above the others, which a region's marks sit on.
pub const FLOATING: isize = 3;
/// Above everything, menu bar and Dock included, where the pickers lie.
pub const SCREEN_SAVER: isize = 1000;

define_class!(
    #[unsafe(super(NSWindow, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "KnightSightLayer"]
    pub struct LayerWindow;

    impl LayerWindow {
        // A borderless window cannot take keys by default, and the pickers and the pinboard need them.
        #[unsafe(method(canBecomeKeyWindow))]
        fn can_become_key_window(&self) -> bool {
            true
        }

        #[unsafe(method(sendEvent:))]
        fn send_event(&self, event: &NSEvent) {
            if !super::deliver(self.windowNumber(), event) {
                unsafe {
                    let _: () = msg_send![super(self), sendEvent: event];
                }
            }
        }
    }
);

/// The height of the main screen, which AppKit counts its coordinates up from.
pub fn main_height(mtm: MainThreadMarker) -> CGFloat {
    NSScreen::screens(mtm).firstObject().map_or(0.0, |main| main.frame().size.height)
}

/// A rectangle in points from the top left corner of the main screen as AppKit has it.
pub fn flip(r: Rect, mtm: MainThreadMarker) -> CGRect {
    CGRect::new(CGPoint::new(r.x.into(), main_height(mtm) - f64::from(r.y + r.height)), CGSize::new(r.width.into(), r.height.into()))
}

/// Where the space for windows begins on the screen that holds the point, below the menu bar.
pub fn screen_top(x: i32, y: i32, mtm: MainThreadMarker) -> i32 {
    let height = main_height(mtm);
    let at = CGPoint::new(x.into(), height - f64::from(y));
    NSScreen::screens(mtm)
        .iter()
        .find(|s| {
            let f = s.frame();
            at.x >= f.origin.x && at.x < f.origin.x + f.size.width && at.y >= f.origin.y && at.y < f.origin.y + f.size.height
        })
        .map_or(0, |s| {
            let v = s.visibleFrame();
            (height - (v.origin.y + v.size.height)).round() as i32
        })
}

pub struct Layer {
    pub window: Retained<LayerWindow>,
    picture: Retained<CALayer>,
    pub shown: bool,
    /// Where it lies, in points from the top left corner of the main screen.
    pub bounds: Rect,
    colour: Option<Rgb>,
}

impl Layer {
    /// `takes_mouse` makes the whole window take clicks, clear parts included. Without it the
    /// mouse passes through to whatever lies below.
    pub fn new(takes_mouse: bool, mtm: MainThreadMarker) -> Layer {
        let frame = CGRect::new(CGPoint::new(0.0, 0.0), CGSize::new(1.0, 1.0));
        let window: Retained<LayerWindow> = unsafe { msg_send![LayerWindow::alloc(mtm), initWithContentRect: frame, styleMask: NSWindowStyleMask::Borderless, backing: NSBackingStoreType::Buffered, defer: false] };
        unsafe { window.setReleasedWhenClosed(false) };
        window.setOpaque(false);
        window.setBackgroundColor(Some(&NSColor::clearColor()));
        window.setHasShadow(false);
        window.setIgnoresMouseEvents(!takes_mouse);
        window.setAcceptsMouseMovedEvents(takes_mouse);
        window.setCollectionBehavior(NSWindowCollectionBehavior::CanJoinAllSpaces | NSWindowCollectionBehavior::Stationary | NSWindowCollectionBehavior::IgnoresCycle | NSWindowCollectionBehavior::FullScreenAuxiliary);
        // A layer the view hosts rather than draws, so AppKit leaves its contents alone.
        let picture = CALayer::new();
        let view = NSView::initWithFrame(NSView::alloc(mtm), frame);
        view.setLayer(Some(&picture));
        view.setWantsLayer(true);
        window.setContentView(Some(&view));
        Layer { window, picture, shown: false, bounds: Rect::default(), colour: None }
    }

    pub fn number(&self) -> isize {
        self.window.windowNumber()
    }

    pub fn place(&mut self, r: Rect) {
        if r != self.bounds {
            self.window.setFrame_display(flip(r, self.window.mtm()), false);
            self.bounds = r;
        }
    }

    pub fn show(&mut self) {
        if !self.shown {
            self.window.orderFrontRegardless();
            self.shown = true;
        }
    }

    pub fn hide(&mut self) {
        if self.shown {
            self.window.orderOut(None);
            self.shown = false;
        }
    }

    pub fn level(&self, level: isize) {
        if self.window.level() != level {
            self.window.setLevel(level);
        }
    }

    /// Moves the window right above another, which may belong to any app.
    pub fn above(&self, other: isize) {
        self.window.orderWindow_relativeTo(NSWindowOrderingMode::Above, other);
    }

    /// Fills the window with one colour, `alpha` of it showing.
    pub fn paint(&mut self, colour: Rgb, alpha: f32) {
        if self.colour != Some(colour) {
            let Rgb(r, g, b) = colour;
            let ns = NSColor::colorWithSRGBRed_green_blue_alpha(f64::from(r) / 255.0, f64::from(g) / 255.0, f64::from(b) / 255.0, 1.0);
            self.window.setBackgroundColor(Some(&ns));
            self.colour = Some(colour);
        }
        self.window.setAlphaValue(alpha.into());
    }

    /// Shows the picture with its top left corner at `at`, in points. The canvas has `scale`
    /// pixels to the point, so it stays sharp on a Retina screen.
    pub fn push(&mut self, canvas: &Canvas, at: (i32, i32), scale: f32, alpha: f32) {
        let size = |pixels: i32| (pixels as f32 / scale).ceil() as i32;
        self.place(Rect::new(at.0, at.1, size(canvas.width), size(canvas.height)));
        if let Some(image) = image(canvas) {
            // A CGImage is the object a layer's contents take.
            let contents = unsafe { &*(&*image as *const objc2_core_graphics::CGImage).cast::<objc2::runtime::AnyObject>() };
            // Without this the layer would fade from the old picture to the new one.
            CATransaction::begin();
            CATransaction::setDisableActions(true);
            unsafe { self.picture.setContents(Some(contents)) };
            self.picture.setContentsScale(scale.into());
            CATransaction::commit();
        }
        self.window.setAlphaValue(alpha.into());
        self.show();
    }

    pub fn make_key(&self) {
        self.window.makeKeyWindow();
    }
}

impl Drop for Layer {
    fn drop(&mut self) {
        self.window.close();
    }
}

/// The canvas as an image the window server can show, copied out of its premultiplied pixels.
fn image(canvas: &Canvas) -> Option<objc2_core_foundation::CFRetained<objc2_core_graphics::CGImage>> {
    let mut pixels = canvas.rgba().to_vec();
    let (width, height) = (canvas.width as usize, canvas.height as usize);
    let space = CGColorSpace::new_device_rgb();
    let context = unsafe { CGBitmapContextCreate(pixels.as_mut_ptr().cast::<c_void>(), width, height, 8, width * 4, space.as_deref(), CGImageAlphaInfo::PremultipliedLast.0) }?;
    CGBitmapContextCreateImage(Some(&context))
}
