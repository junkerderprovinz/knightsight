//! The window that shows the own desk. The person's mouse and keyboard work there while it is in
//! front.

use std::cell::RefCell;
use std::sync::Arc;
use std::sync::mpsc::Sender;

use dispatch2::DispatchQueue;
use knightsight_app_core::DeskEvent;
use knightsight_app_core::lang::Lang;
use knightsight_tisch::{Desk, Picture, View};
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{AllocAnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{NSBackingStoreType, NSColor, NSEvent, NSResponder, NSTrackingArea, NSTrackingAreaOptions, NSView, NSWindow, NSWindowDelegate, NSWindowStyleMask};
use objc2_core_foundation::{CFRetained, Type};
use objc2_foundation::{NSNotification, NSObjectProtocol, NSPoint, NSRect, NSSize, NSString};
use objc2_quartz_core::kCAGravityResizeAspect;
use tauri::WebviewWindow;

use crate::platform::place::Place;

thread_local! {
    static WINDOW: RefCell<Option<(Retained<NSWindow>, Retained<Screen>)>> = const { RefCell::new(None) };
}

struct Held {
    view: View,
    tell: Sender<DeskEvent>,
}

define_class!(
    // SAFETY: NSView allows subclasses, and this one does not implement Drop.
    #[unsafe(super(NSView, NSResponder))]
    #[thread_kind = MainThreadOnly]
    #[name = "KnightSightDeskView"]
    #[ivars = Held]
    struct Screen;

    impl Screen {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        #[unsafe(method(acceptsFirstResponder))]
        fn accepts_first_responder(&self) -> bool {
            true
        }

        #[unsafe(method(mouseMoved:))]
        fn mouse_moved(&self, event: &NSEvent) {
            self.point(event);
        }

        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, event: &NSEvent) {
            self.point(event);
        }

        #[unsafe(method(mouseDragged:))]
        fn mouse_dragged(&self, event: &NSEvent) {
            self.point(event);
        }

        #[unsafe(method(mouseUp:))]
        fn mouse_up(&self, event: &NSEvent) {
            self.point(event);
        }

        #[unsafe(method(rightMouseDown:))]
        fn right_mouse_down(&self, event: &NSEvent) {
            self.point(event);
        }

        #[unsafe(method(rightMouseDragged:))]
        fn right_mouse_dragged(&self, event: &NSEvent) {
            self.point(event);
        }

        #[unsafe(method(rightMouseUp:))]
        fn right_mouse_up(&self, event: &NSEvent) {
            self.point(event);
        }

        #[unsafe(method(otherMouseDown:))]
        fn other_mouse_down(&self, event: &NSEvent) {
            self.point(event);
        }

        #[unsafe(method(otherMouseDragged:))]
        fn other_mouse_dragged(&self, event: &NSEvent) {
            self.point(event);
        }

        #[unsafe(method(otherMouseUp:))]
        fn other_mouse_up(&self, event: &NSEvent) {
            self.point(event);
        }

        #[unsafe(method(scrollWheel:))]
        fn scroll_wheel(&self, event: &NSEvent) {
            self.point(event);
        }

        #[unsafe(method(keyDown:))]
        fn key_down(&self, event: &NSEvent) {
            self.key(event);
        }

        #[unsafe(method(keyUp:))]
        fn key_up(&self, event: &NSEvent) {
            self.key(event);
        }

        #[unsafe(method(flagsChanged:))]
        fn flags_changed(&self, event: &NSEvent) {
            self.key(event);
        }

        /// Shortcuts belong to the desk as well, before the panel's own menu gets them.
        #[unsafe(method(performKeyEquivalent:))]
        fn perform_key_equivalent(&self, event: &NSEvent) -> bool {
            self.key(event);
            true
        }
    }

    unsafe impl NSObjectProtocol for Screen {}

    unsafe impl NSWindowDelegate for Screen {
        #[unsafe(method(windowWillClose:))]
        fn window_will_close(&self, _: &NSNotification) {
            let _ = self.ivars().tell.send(DeskEvent::Shown(false));
            // AppKit still uses the window until it is done with this.
            DispatchQueue::main().exec_async(|| drop(WINDOW.take()));
        }
    }
);

impl Screen {
    fn point(&self, event: &NSEvent) {
        let at = self.convertPoint_fromView(event.locationInWindow(), None);
        let view = &self.ivars().view;
        let size = self.bounds().size;
        let at = Place::fit(view.size(), size.width, size.height).on_desk(view.size(), (at.x, at.y));
        if let Some(event) = event.CGEvent() {
            view.pass(&event, Some(at));
        }
    }

    fn key(&self, event: &NSEvent) {
        if let Some(event) = event.CGEvent() {
            self.ivars().view.pass(&event, None);
        }
    }
}

/// Brings the desk onto the screen.
pub fn show(desk: Arc<Desk>, tell: Sender<DeskEvent>, _panel: WebviewWindow) {
    DispatchQueue::main().exec_async(move || {
        let Some(main) = MainThreadMarker::new() else { return };
        if WINDOW.with_borrow(Option::is_none) {
            WINDOW.set(Some(open(&desk, tell.clone(), main)));
            let _ = tell.send(DeskEvent::Shown(true));
        }
        WINDOW.with_borrow(|open| {
            if let Some((window, _)) = open {
                window.makeKeyAndOrderFront(None);
            }
        });
    });
}

pub fn close() {
    DispatchQueue::main().exec_async(|| {
        let window = WINDOW.with_borrow(|open| open.as_ref().map(|(window, _)| window.clone()));
        if let Some(window) = window {
            window.close();
        }
    });
}

fn open(desk: &Desk, tell: Sender<DeskEvent>, main: MainThreadMarker) -> (Retained<NSWindow>, Retained<Screen>) {
    let view = desk.view(|picture| {
        let picture = Shown(picture.retain());
        DispatchQueue::main().exec_async(move || picture.draw());
    });
    let area = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(view.size().width.into(), view.size().height.into()));
    let screen: Retained<Screen> = unsafe { msg_send![super(Screen::alloc(main).set_ivars(Held { view, tell })), initWithFrame: area] };
    screen.setWantsLayer(true);
    if let Some(layer) = screen.layer() {
        layer.setContentsGravity(unsafe { kCAGravityResizeAspect });
        layer.setBackgroundColor(Some(&NSColor::blackColor().CGColor()));
    }
    let moves = NSTrackingAreaOptions::MouseMoved | NSTrackingAreaOptions::ActiveInKeyWindow | NSTrackingAreaOptions::InVisibleRect;
    let tracked = unsafe { NSTrackingArea::initWithRect_options_owner_userInfo(NSTrackingArea::alloc(), area, moves, Some(&screen), None) };
    screen.addTrackingArea(&tracked);

    let style = NSWindowStyleMask::Titled | NSWindowStyleMask::Closable | NSWindowStyleMask::Miniaturizable | NSWindowStyleMask::Resizable;
    let window = unsafe { NSWindow::initWithContentRect_styleMask_backing_defer(main.alloc(), area, style, NSBackingStoreType::Buffered, false) };
    unsafe { window.setReleasedWhenClosed(false) };
    window.setTitle(&NSString::from_str(Lang::spoken().desk_title()));
    window.setContentMinSize(NSSize::new(320.0, 200.0));
    window.setContentView(Some(&screen));
    window.setDelegate(Some(ProtocolObject::from_ref(&*screen)));
    window.makeFirstResponder(Some(&screen));
    window.center();
    (window, screen)
}

/// A picture of the desk on its way to the window.
struct Shown(CFRetained<Picture>);

// Any thread may hold a surface, and only the main one reads it here.
unsafe impl Send for Shown {}

impl Shown {
    fn draw(&self) {
        WINDOW.with_borrow(|open| {
            if let Some(layer) = open.as_ref().and_then(|(_, screen)| screen.layer()) {
                unsafe { layer.setContents(Some(self.0.as_ref())) };
            }
        });
    }
}
