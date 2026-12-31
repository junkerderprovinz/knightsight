//! The own desk on Linux: the tisch crate runs it, and a window of the panel shows it.

use std::env;
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};

use gtk::glib;
use gtk::prelude::*;
use knightsight_app_core::DeskEvent;
use knightsight_app_core::snapshot::Desk;
use knightsight_protocol::Reply;
use knightsight_tisch::Error;
use tauri::WebviewWindow;

use super::window;

/// Makes a start of the panel's program the desk's helper instead.
pub const HELPER: &str = "--own-desk";

#[derive(Default)]
pub struct OwnDesk {
    running: Mutex<Option<Running>>,
}

struct Running {
    desk: Arc<knightsight_tisch::Desk>,
    tell: Sender<DeskEvent>,
    panel: WebviewWindow,
    closed: Arc<AtomicBool>,
    waiting: JoinHandle<()>,
}

impl OwnDesk {
    /// The desk before it is first opened. A Flatpak cannot reach the X server it needs.
    pub fn state() -> Desk {
        if env::var_os("FLATPAK_ID").is_some() || Path::new("/.flatpak-info").exists() {
            return Desk::Unsupported;
        }
        knightsight_tisch::Desk::missing().map_or(Desk::Closed, |program| Desk::Missing { program })
    }

    fn slot(&self) -> MutexGuard<'_, Option<Running>> {
        self.running.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Opens the desk and returns once it is up. The events tell how it went and when it ends by
    /// itself.
    pub fn open(&self, panel: &WebviewWindow) -> Receiver<DeskEvent> {
        let (tell, told) = mpsc::channel();
        let opened = env::current_exe().map_err(Error::from).and_then(|program| knightsight_tisch::Desk::open(Command::new(program).arg(HELPER)));
        let _ = tell.send(match &opened {
            Ok(_) => DeskEvent::Connected,
            Err(Error::Missing(program)) => DeskEvent::Missing(program),
            Err(Error::Io(_)) => DeskEvent::BrokeOff,
        });
        if let Ok((desk, ended)) = opened {
            let closed = Arc::new(AtomicBool::new(false));
            let (by_person, over) = (Arc::clone(&closed), tell.clone());
            let waiting = thread::spawn(move || {
                ended.wait();
                // A desk the person closed may be open again by now.
                if !by_person.load(Ordering::Relaxed) {
                    let _ = over.send(DeskEvent::Ended);
                }
            });
            *self.slot() = Some(Running { desk: Arc::new(desk), tell, panel: panel.clone(), closed, waiting });
        }
        told
    }

    /// The desk's reply to a request, or `None` where none is open.
    pub fn relay(&self, line: &str) -> Option<Reply> {
        let desk = Arc::clone(&self.slot().as_ref()?.desk);
        Some(desk.relay(line))
    }

    pub fn show(&self, visible: bool) {
        let Some((desk, tell, panel)) = self.slot().as_ref().map(|running| (Arc::clone(&running.desk), running.tell.clone(), running.panel.clone())) else { return };
        glib::MainContext::default().invoke(move || {
            if visible {
                window::show(&desk, tell, panel.gtk_window().ok().and_then(|window| window.icon()));
            } else {
                window::close();
            }
        });
    }

    /// Ends the desk and waits until its programs are gone.
    pub fn close(&self) {
        let Some(running) = self.slot().take() else { return };
        running.closed.store(true, Ordering::Relaxed);
        running.desk.end();
        let _ = running.waiting.join();
    }
}
