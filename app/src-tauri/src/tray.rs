//! The icon in the notification area, where the panel goes when its window is put away.

use std::sync::Arc;
use std::thread;

use knightsight_app_core::lang::Lang;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Window, Wry};

use crate::shell::Shell;

const ICON: &str = "main";
const SHOW: &str = "show";
const STOP: &str = "stop";
const QUIT: &str = "quit";

fn menu(handle: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let lang = Lang::spoken();
    Menu::with_items(
        handle,
        &[
            &MenuItem::with_id(handle, SHOW, lang.tray_show(), true, None::<&str>)?,
            &MenuItem::with_id(handle, STOP, lang.tray_stop(), true, None::<&str>)?,
            &MenuItem::with_id(handle, QUIT, lang.tray_quit(), true, None::<&str>)?,
        ],
    )
}

/// Puts the menu into the language the app speaks.
pub fn translate(handle: &AppHandle) -> tauri::Result<()> {
    match handle.tray_by_id(ICON) {
        Some(tray) => tray.set_menu(Some(menu(handle)?)),
        None => Ok(()),
    }
}

pub fn build(handle: &AppHandle, shell: &Arc<Shell>) -> tauri::Result<()> {
    let mut tray = TrayIconBuilder::with_id(ICON).tooltip("KnightSight").menu(&menu(handle)?).show_menu_on_left_click(false);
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
    Ok(())
}

pub fn put_away(window: &Window) {
    // A second start shows the hidden panel past Tauri, which then still takes it for hidden and
    // would skip hiding it.
    #[cfg(windows)]
    let _ = window.show();
    let _ = window.hide();
}

/// Brings the panel's window back and forward.
pub fn show(handle: &AppHandle) {
    if let Some(main) = handle.get_webview_window("main") {
        let _ = main.unminimize();
        let _ = main.show();
        let _ = main.set_focus();
    }
}
