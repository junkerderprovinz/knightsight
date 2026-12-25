//! The overlay where it has no windows of its own: commands are taken and dropped, and a picker
//! closes at once with nothing picked.

use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;

use crate::{Command, Event, Shown};

/// The thread waits on the channel itself, so sending is all the waking it needs.
pub struct Waker;

impl Waker {
    pub fn wake(&self) {}
}

pub fn start(commands: Receiver<Command>, events: Sender<Event>, _shown: Arc<Mutex<Shown>>) -> Waker {
    thread::spawn(move || {
        for command in commands {
            match command {
                Command::Pick(_) => {
                    let _ = events.send(Event::Picked(None));
                }
                Command::StepAside(done) => {
                    let _ = done.send(());
                }
                Command::Quit => break,
                _ => {}
            }
        }
    });
    Waker
}

#[cfg(test)]
mod tests {
    use crate::{Event, Overlay, Pick};

    #[test]
    fn a_picker_without_windows_answers_with_nothing() {
        let (overlay, events) = Overlay::start();
        overlay.pick(Pick::Region);
        assert_eq!(events.recv().unwrap(), Event::Picked(None));
    }
}
