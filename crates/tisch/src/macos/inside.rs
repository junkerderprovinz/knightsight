//! The helper: it owns the desk's screen and answers the panel's requests on its standard input
//! until the panel hangs up.

use std::io::{self, BufRead, Write};
use std::panic::{self, AssertUnwindSafe};
use std::process::{self, ExitCode};
use std::thread;
use std::time::Duration;

use knightsight_desk::macos::Alone;
use knightsight_desk::{Share, answer};
use knightsight_protocol::{Notes, encode};
use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy};
use objc2_core_foundation::{CFRunLoop, kCFRunLoopDefaultMode};
use serde_json::Map;

use super::display::Display;
use super::programs::Started;
use crate::setup::Size;

/// Holds the own desk for as long as the panel holds the other end of the standard input.
pub fn inside() -> ExitCode {
    let Some(main) = MainThreadMarker::new() else { return ExitCode::FAILURE };
    // The window server answers only an app, and this one shows up nowhere.
    NSApplication::sharedApplication(main).setActivationPolicy(NSApplicationActivationPolicy::Prohibited);
    let Some(display) = Display::new("KnightSight", Size::default()) else { return ExitCode::FAILURE };
    let programs = Started::on(display.id);
    let served = programs.clone();
    thread::spawn(move || {
        // The main run loop never ends, so a panic here would leave the panel waiting for good.
        let _ = panic::catch_unwind(AssertUnwindSafe(|| serve(display.id, served.clone())));
        served.end();
        process::exit(0);
    });
    programs.give_the_front_back();
    loop {
        // It returns at once while it has nothing to wait for.
        CFRunLoop::run_in_mode(unsafe { kCFRunLoopDefaultMode }, 3600.0, false);
        thread::sleep(Duration::from_millis(20));
    }
}

fn serve(display: u32, programs: Started) -> io::Result<()> {
    let mut share = Share::new(Alone::new(display, "Own desk", programs));
    // The panel answers notes itself and never sends them here.
    let mut no_notes = |_: &Notes| Map::new();
    let mut output = io::stdout().lock();
    writeln!(output, "{display}")?;
    for line in io::stdin().lock().lines() {
        output.write_all(encode(&answer(&line?, Some(&mut share), &mut no_notes)).as_bytes())?;
        output.flush()?;
    }
    Ok(())
}
