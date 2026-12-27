//! The icon in the notification area, where the panel goes when its window is closed.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};

use crate::shell::Shell;

const SHOW: &str = "show";
const STOP: &str = "stop";
const QUIT: &str = "quit";

static SHOWN: AtomicBool = AtomicBool::new(false);

/// Whether the icon made it into the notification area.
pub fn is_shown() -> bool {
    SHOWN.load(Ordering::SeqCst)
}

pub fn build(handle: &AppHandle, shell: &Arc<Shell>) -> tauri::Result<()> {
    let lang = shell.lang();
    let menu = Menu::with_items(
        handle,
        &[
            &MenuItem::with_id(handle, SHOW, lang.tray_show(), true, None::<&str>)?,
            &MenuItem::with_id(handle, STOP, lang.tray_stop(), true, None::<&str>)?,
            &MenuItem::with_id(handle, QUIT, lang.tray_quit(), true, None::<&str>)?,
        ],
    )?;
    let mut tray = TrayIconBuilder::with_id("main").tooltip("KnightSight").menu(&menu).show_menu_on_left_click(false);
    if let Some(icon) = handle.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    let stopper = shell.clone();
    tray.on_menu_event(move |handle, event| match event.id().as_ref() {
        SHOW => show(handle),
        // Stopping waits for a request still running on the share, which the menu's thread
        // should not.
        STOP => {
            let shell = stopper.clone();
            thread::spawn(move || shell.stop_share());
        }
        QUIT => handle.exit(0),
        _ => {}
    })
    .on_tray_icon_event(|tray, event| {
        if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
            show(tray.app_handle());
        }
    })
    .build(handle)?;
    SHOWN.store(true, Ordering::SeqCst);
    Ok(())
}

/// Brings the panel's window back and forward.
pub fn show(handle: &AppHandle) {
    if let Some(main) = handle.get_webview_window("main") {
        let _ = main.unminimize();
        let _ = main.show();
        let _ = main.set_focus();
    }
}
