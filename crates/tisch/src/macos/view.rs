//! The person's way onto the desk: its picture as it changes, and their mouse and keyboard.

use std::sync::{Mutex, PoisonError, mpsc};
use std::time::Duration;

use block2::RcBlock;
use dispatch2::DispatchQueue;
use knightsight_desk::macos::Hands;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{AllocAnyThread, DefinedClass, define_class, msg_send};
use objc2_core_graphics::CGEvent;
use objc2_core_media::CMSampleBuffer;
use objc2_core_video::CVPixelBufferGetIOSurface;
use objc2_foundation::{NSArray, NSError, NSObject, NSObjectProtocol};
use objc2_io_surface::IOSurfaceRef;
use objc2_screen_capture_kit::{SCContentFilter, SCShareableContent, SCStream, SCStreamConfiguration, SCStreamOutput, SCStreamOutputType};

use crate::setup::Size;

pub type Picture = IOSurfaceRef;

const WAIT: Duration = Duration::from_secs(3);

pub struct View {
    stream: Option<Stream>,
    hands: Mutex<Hands>,
}

impl View {
    pub(super) fn new(display: u32, show: impl Fn(&Picture) + Send + 'static) -> View {
        View { stream: follow(display, Box::new(show)), hands: Mutex::new(Hands::on(display)) }
    }

    pub fn size(&self) -> Size {
        Size::default()
    }

    /// Hands a mouse or key event of the person's to the desk. A mouse event needs the point on
    /// the desk it belongs to.
    pub fn pass(&self, event: &CGEvent, at: Option<(i32, i32)>) {
        self.hands.lock().unwrap_or_else(PoisonError::into_inner).pass(event, at);
    }
}

struct Stream {
    stream: Retained<SCStream>,
    /// The stream drops its pictures once nobody else holds what takes them.
    _pictures: Retained<Pictures>,
}

impl Drop for View {
    fn drop(&mut self) {
        if let Some(Stream { stream, .. }) = &self.stream {
            unsafe { stream.stopCaptureWithCompletionHandler(None) };
        }
    }
}

type Show = Box<dyn Fn(&Picture) + Send>;

define_class!(
    // SAFETY: NSObject asks nothing of its subclasses, and this one does not implement Drop.
    #[unsafe(super(NSObject))]
    #[name = "KnightSightDeskPictures"]
    #[ivars = Show]
    struct Pictures;

    unsafe impl NSObjectProtocol for Pictures {}

    unsafe impl SCStreamOutput for Pictures {
        #[unsafe(method(stream:didOutputSampleBuffer:ofType:))]
        fn arrived(&self, _: &SCStream, sample: &CMSampleBuffer, _: SCStreamOutputType) {
            // A sample without a picture says that nothing has changed.
            if let Some(surface) = unsafe { sample.image_buffer() }.and_then(|image| CVPixelBufferGetIOSurface(Some(&image))) {
                (self.ivars())(&surface);
            }
        }
    }
);

fn follow(display: u32, show: Show) -> Option<Stream> {
    let (found, wait) = mpsc::channel();
    let handler = RcBlock::new(move |content: *mut SCShareableContent, _: *mut NSError| {
        let _ = found.send(unsafe { Retained::retain(content) });
    });
    unsafe { SCShareableContent::getShareableContentWithCompletionHandler(&handler) };
    let content = wait.recv_timeout(WAIT).ok().flatten()?;
    let screen = unsafe { content.displays() }.iter().find(|screen| unsafe { screen.displayID() } == display)?;
    let Size { width, height } = Size::default();
    unsafe {
        let filter = SCContentFilter::initWithDisplay_excludingWindows(SCContentFilter::alloc(), &screen, &NSArray::new());
        let config = SCStreamConfiguration::new();
        config.setWidth(width as usize);
        config.setHeight(height as usize);
        config.setPixelFormat(u32::from_be_bytes(*b"BGRA"));
        config.setShowsCursor(false);
        let stream = SCStream::initWithFilter_configuration_delegate(SCStream::alloc(), &filter, &config, None);
        let pictures: Retained<Pictures> = msg_send![super(Pictures::alloc().set_ivars(show)), init];
        let queue = DispatchQueue::new("io.github.junkerderprovinz.knightsight.desk", None);
        stream.addStreamOutput_type_sampleHandlerQueue_error(ProtocolObject::from_ref(&*pictures), SCStreamOutputType::Screen, Some(&queue)).ok()?;
        stream.startCaptureWithCompletionHandler(None);
        Some(Stream { stream, _pictures: pictures })
    }
}
