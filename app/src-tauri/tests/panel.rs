//! The panel's window from the outside, the way a person on Windows meets it.
#![cfg(windows)]

use std::process::{Child, Command};
use std::thread;
use std::time::{Duration, Instant};

use knightsight_app_core::instance::PANEL_CLASS;
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{FindWindowExW, FindWindowW, GetWindowThreadProcessId, IsWindowVisible, PostMessageW, WM_CLOSE};
use windows::core::{HSTRING, PCWSTR, w};

const EXE: &str = env!("CARGO_BIN_EXE_knightsight-app");

struct Panel(Child);

impl Panel {
    fn start() -> Self {
        Self(Command::new(EXE).spawn().unwrap())
    }

    /// Closing the panel before its tray icon is there ends the app.
    fn wait_for_tray(&self) {
        let end = Instant::now() + Duration::from_secs(60);
        while !self.has_window(w!("tray_icon_app")) {
            assert!(Instant::now() < end, "the tray icon did not appear");
            thread::sleep(Duration::from_millis(100));
        }
    }

    fn has_window(&self, class: PCWSTR) -> bool {
        let mut last = None;
        while let Ok(window) = unsafe { FindWindowExW(None, last, class, None) } {
            let mut pid = 0;
            unsafe { GetWindowThreadProcessId(window, Some(&mut pid)) };
            if pid == self.0.id() {
                return true;
            }
            last = Some(window);
        }
        false
    }
}

impl Drop for Panel {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn wait_for(visible: bool, after: &str) {
    let end = Instant::now() + Duration::from_secs(30);
    let class = HSTRING::from(PANEL_CLASS);
    loop {
        let found = unsafe { FindWindowW(&class, None) }.ok().map(|panel| unsafe { IsWindowVisible(panel) }.as_bool());
        if found == Some(visible) {
            return;
        }
        assert!(Instant::now() < end, "after {after} the panel should be visible: {visible}, but is: {found:?}");
        thread::sleep(Duration::from_millis(100));
    }
}

fn close() {
    unsafe {
        let panel = FindWindowW(&HSTRING::from(PANEL_CLASS), None).unwrap();
        PostMessageW(Some(panel), WM_CLOSE, WPARAM(0), LPARAM(0)).unwrap();
    }
}

#[test]
#[ignore = "opens the real panel on the desktop"]
fn the_panel_closes_again_after_a_second_start_brought_it_back() {
    let panel = Panel::start();
    panel.wait_for_tray();
    wait_for(true, "the first start");
    close();
    wait_for(false, "the first close");

    let _second = Panel::start();
    wait_for(true, "the second start");
    close();
    wait_for(false, "the second close");
}
