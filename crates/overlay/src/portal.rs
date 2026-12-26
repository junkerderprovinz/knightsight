//! The overlay in a Wayland session, where a program cannot lay windows of its own over the
//! others. The desktop's dialog picks the share and the desktop itself shows that it runs, so
//! nothing is drawn: the thread only answers the pickers and watches the share end.

use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use knightsight_desk::x11;
use knightsight_wayland::{Kind, PortalDesk};

use crate::elsewhere::Waker;
use crate::{Command, Event, Pick, Picked, Share, Shown};

const WATCH: Duration = Duration::from_millis(250);

pub fn start(commands: Receiver<Command>, events: Sender<Event>, _shown: Arc<Mutex<Shown>>) -> Waker {
    thread::Builder::new()
        .name("knightsight-overlay".into())
        .spawn(move || {
            let mut framed = None;
            loop {
                match commands.recv_timeout(WATCH) {
                    Ok(Command::Quit) | Err(RecvTimeoutError::Disconnected) => break,
                    Ok(Command::Pick(kind)) => {
                        let _ = events.send(Event::Picked(pick(&kind)));
                    }
                    Ok(Command::Frame(frame)) => framed = frame.map(|f| f.share),
                    Ok(Command::StepAside(done)) => {
                        let _ = done.send(());
                    }
                    Ok(_) | Err(RecvTimeoutError::Timeout) => {}
                }
                if framed.is_some_and(ended) {
                    framed = None;
                    let _ = events.send(Event::Gone);
                }
            }
        })
        .expect("the overlay's thread starts");
    Waker
}

/// A region is a whole screen here, as nothing can be drawn over the screen to drag one.
fn pick(kind: &Pick) -> Option<Picked> {
    match kind {
        Pick::Window => knightsight_wayland::choose(Kind::Window).ok().flatten().map(|chosen| Picked::Window(chosen.id)),
        Pick::Region => knightsight_wayland::choose(Kind::Screen).ok().flatten().map(|chosen| Picked::Region(chosen.area)),
        Pick::Screen { .. } => knightsight_wayland::choose(Kind::Screen).ok().flatten().map(|chosen| Picked::Screen { number: number(chosen.area), area: chosen.area }),
    }
}

/// Where a screen stands among the screens, counted from 1. Xwayland, where it runs, lists them
/// in the desktop's own layout.
fn number(area: crate::Rect) -> usize {
    x11::screens().iter().position(|s| (s.x, s.y) == (area.x, area.y)).map_or(1, |i| i + 1)
}

fn ended(share: Share) -> bool {
    match share {
        Share::Window(id) => knightsight_wayland::window(id).is_none(),
        Share::Region(area) => PortalDesk::region(area).is_none_or(|desk| desk.is_gone()),
    }
}
