// The panel's window. Every command the front end calls is registered here under the name
// app/src/lib/backend/tauri.ts uses, and the shell answers it. A command refuses only when the
// core cannot be reached; whatever goes wrong on the share shows in the snapshot.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod platform;
mod shell;
mod tray;

use std::panic::{self, AssertUnwindSafe};
use std::process::ExitCode;
use std::sync::Arc;

use knightsight_app_core::bar::Solid;
use knightsight_app_core::snapshot::{Snapshot, TargetKind, Tool};
use knightsight_app_core::{instance, update};
use tauri::{AppHandle, Manager, RunEvent, State, WebviewWindowBuilder, Window, WindowEvent};
#[cfg(target_os = "linux")]
use tauri::{WebviewUrl, utils::config::WindowConfig};

use crate::platform::Platform;
use crate::shell::Shell;

type Shared<'a> = State<'a, Arc<Shell>>;
type Done = Result<(), String>;

#[tauri::command]
async fn snapshot(shell: Shared<'_>) -> Result<Snapshot, String> {
    Ok(shell.snapshot())
}

#[tauri::command]
async fn pick_target(shell: Shared<'_>, kind: TargetKind) -> Done {
    shell.pick(kind);
    Ok(())
}

#[tauri::command]
async fn cancel_pick(shell: Shared<'_>) -> Done {
    shell.cancel_pick();
    Ok(())
}

#[tauri::command]
async fn start_share(shell: Shared<'_>) -> Done {
    shell.start_share();
    Ok(())
}

#[tauri::command]
async fn stop_share(shell: Shared<'_>) -> Done {
    shell.stop_share();
    Ok(())
}

#[tauri::command]
async fn dismiss_error(shell: Shared<'_>) -> Done {
    shell.update(|app| app.dismiss_error());
    Ok(())
}

#[tauri::command]
async fn toggle_pinboard(shell: Shared<'_>) -> Done {
    shell.toggle_pinboard();
    Ok(())
}

#[tauri::command]
async fn set_tool(shell: Shared<'_>, tool: Tool) -> Done {
    shell.update(|app| app.set_tool(tool));
    Ok(())
}

#[tauri::command]
async fn set_bar_colour(shell: Shared<'_>, colour: String) -> Done {
    shell.update(|app| app.set_bar_colour(&colour));
    Ok(())
}

#[tauri::command]
async fn set_pen_width(shell: Shared<'_>, width: f64) -> Done {
    shell.update(|app| app.set_pen_width(width));
    Ok(())
}

#[tauri::command]
async fn set_close_to_tray(shell: Shared<'_>, on: bool) -> Done {
    shell.update(|app| app.set_close_to_tray(on));
    Ok(())
}

#[tauri::command]
async fn set_minimise_to_tray(shell: Shared<'_>, on: bool) -> Done {
    shell.update(|app| app.set_minimise_to_tray(on));
    Ok(())
}

#[tauri::command]
async fn set_language(shell: Shared<'_>, code: String) -> Done {
    shell.set_language(&code);
    Ok(())
}

/// The page's own minimise button.
#[tauri::command]
async fn minimise(window: Window, shell: Shared<'_>) -> Done {
    if shell.minimises_to_tray() {
        tray::put_away(&window);
    } else {
        let _ = window.minimize();
    }
    Ok(())
}

/// The boxes the bar's page draws, which alone take the mouse, the bar itself first. While a
/// button is `held` the page asks for its whole window instead.
#[tauri::command]
async fn set_bar_shape(shell: Shared<'_>, solids: Vec<Solid>, held: bool) -> Done {
    shell.set_bar_shape(solids, held);
    Ok(())
}

/// Puts a dragged bar back at the bottom of the share.
#[tauri::command]
async fn reset_bar(shell: Shared<'_>) -> Done {
    shell.reset_bar();
    Ok(())
}

/// The boxes the note card's page draws, the card itself first, as the bar's page reports its own.
#[tauri::command]
async fn set_card_shape(shell: Shared<'_>, solids: Vec<Solid>, held: bool) -> Done {
    shell.set_card_shape(solids, held);
    Ok(())
}

#[tauri::command]
async fn toggle_marks(shell: Shared<'_>) -> Done {
    shell.update(|app| app.toggle_marks());
    Ok(())
}

/// The name 1.x put on new notes, for a page that has none of its own yet.
#[tauri::command]
fn legacy_name() -> String {
    Platform::legacy().author().unwrap_or_default().to_owned()
}

/// The accent the system is set to, as `#0078D7`, where the page cannot read it itself.
#[tauri::command]
fn system_accent() -> Option<String> {
    Platform::system_accent()
}

#[tauri::command]
async fn toggle_note_list(shell: Shared<'_>) -> Done {
    shell.update(|app| app.toggle_note_list());
    Ok(())
}

#[tauri::command]
async fn save_note(shell: Shared<'_>, id: u32, text: String, author: String) -> Done {
    shell.update(|app| app.save_note(id, &text, &author));
    Ok(())
}

#[tauri::command]
async fn delete_note(shell: Shared<'_>, id: u32) -> Done {
    shell.update(|app| app.delete_note(id));
    Ok(())
}

#[tauri::command]
async fn undo_stroke(shell: Shared<'_>, id: u32) -> Done {
    shell.update(|app| app.undo_stroke(id));
    Ok(())
}

#[tauri::command]
async fn drop_note(shell: Shared<'_>) -> Done {
    shell.update(|app| app.drop_note());
    Ok(())
}

#[tauri::command]
async fn go_to_note(shell: Shared<'_>, id: u32) -> Done {
    shell.go_to_note(id);
    Ok(())
}

#[tauri::command]
async fn send_notes(shell: Shared<'_>) -> Done {
    shell.send_notes();
    Ok(())
}

#[tauri::command]
async fn approve(shell: Shared<'_>, with_notes: bool) -> Done {
    shell.approve(with_notes);
    Ok(())
}

#[tauri::command]
async fn save_notes_file(shell: Shared<'_>) -> Done {
    shell.save_notes();
    Ok(())
}

#[tauri::command]
async fn set_up_desk(shell: Shared<'_>) -> Done {
    shell.set_up_desk();
    Ok(())
}

#[tauri::command]
async fn open_desk(shell: Shared<'_>) -> Done {
    shell.open_desk();
    Ok(())
}

#[tauri::command]
async fn show_desk(shell: Shared<'_>, visible: bool) -> Done {
    shell.show_desk(visible);
    Ok(())
}

#[tauri::command]
async fn close_desk(shell: Shared<'_>) -> Done {
    shell.close_desk();
    Ok(())
}

#[tauri::command]
async fn remove_desk(shell: Shared<'_>) -> Done {
    shell.remove_desk();
    Ok(())
}

/// Opens a web page in the person's browser. Nothing but a web address is handed on.
#[tauri::command]
fn open_url(url: String) -> Done {
    if url.starts_with("https://") || url.starts_with("http://") {
        Platform::open_url(&url);
    }
    Ok(())
}

/// The newer version on GitHub, if there is one.
#[tauri::command]
async fn check_for_update() -> Result<Option<String>, String> {
    let version = env!("CARGO_PKG_VERSION");
    let client = reqwest::Client::builder().user_agent(format!("KnightSight/{version}")).build().map_err(|e| e.to_string())?;
    let response = client.get(update::LATEST).header("Accept", "application/vnd.github+json").send().await.map_err(|e| e.to_string())?;
    let answer = response.error_for_status().map_err(|e| e.to_string())?.text().await.map_err(|e| e.to_string())?;
    Ok(update::newer(&answer, version))
}

/// The panel's window. It is built here rather than from the config alone so that on Windows,
/// where WebView2 hands a popup its opener, PayPal's wallet can log the donor in.
fn panel(handle: &AppHandle) -> tauri::Result<()> {
    let Some(config) = handle.config().app.windows.iter().find(|window| window.label == "main").cloned() else { return Ok(()) };
    // KWin draws a title bar of its own, and the page then leaves its bar out.
    #[cfg(target_os = "linux")]
    let config = if Platform::draws_title_bar() { WindowConfig { decorations: true, url: WebviewUrl::App("index.html?frame=system".into()), ..config } } else { config };
    let builder = WebviewWindowBuilder::from_config(handle, &config)?.title(instance::panel_title(env!("CARGO_PKG_VERSION")));
    #[cfg(windows)]
    let builder = builder.on_new_window(|url, _| {
        use tauri::webview::NewWindowResponse;
        if knightsight_app_core::popup::allowed(url.as_str()) { NewWindowResponse::Allow } else { NewWindowResponse::Deny }
    });
    builder.build()?;
    Ok(())
}

fn main() -> ExitCode {
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    if let Some(code) = Platform::desk_helper() {
        return code;
    }
    if !Platform::first_instance() || !Platform::webview_ready() {
        return ExitCode::SUCCESS;
    }
    let context = tauri::generate_context!();
    // Wayland names a window after the program, and the desktop finds its icon by that name.
    #[cfg(target_os = "linux")]
    gtk::glib::set_prgname(Some(&context.config().identifier));
    tauri::Builder::default()
        .setup(|app| {
            panel(app.handle())?;
            let shell = Shell::start(app.handle().clone());
            // On Linux the tray loads libayatana-appindicator as it starts and panics where the
            // desktop lacks it. The panel then does without.
            if let Ok(built) = panic::catch_unwind(AssertUnwindSafe(|| tray::build(app.handle(), &shell))) {
                built?;
                shell.update(|app| app.set_tray(true));
            }
            let handle = app.handle().clone();
            Platform::on_second_start(move || tray::show(&handle));
            app.manage(shell);
            Ok(())
        })
        .on_window_event(|window, event| match event {
            WindowEvent::CloseRequested { api, .. } if window.label() == "main" => {
                // Quitting waits until the own desk is signed out, which the panel need not show.
                api.prevent_close();
                tray::put_away(window);
                if !window.try_state::<Arc<Shell>>().is_some_and(|shell| shell.closes_to_tray()) {
                    window.app_handle().exit(0);
                }
            }
            // The taskbar minimises the panel past the page's button.
            WindowEvent::Resized(_) if window.label() == "main" && window.is_minimized().unwrap_or(false) => {
                if window.try_state::<Arc<Shell>>().is_some_and(|shell| shell.minimises_to_tray()) {
                    tray::put_away(window);
                }
            }
            WindowEvent::Moved(to) if window.label() == shell::BAR => {
                if let Some(shell) = window.try_state::<Arc<Shell>>() {
                    shell.bar_moved(*to, window.scale_factor().unwrap_or(1.0));
                }
            }
            WindowEvent::Moved(_) if window.label() == shell::CARD => {
                if let Some(shell) = window.try_state::<Arc<Shell>>() {
                    shell.card_moved();
                }
            }
            _ => {}
        })
        .invoke_handler(tauri::generate_handler![
            snapshot,
            pick_target,
            cancel_pick,
            start_share,
            stop_share,
            dismiss_error,
            toggle_pinboard,
            set_tool,
            set_bar_colour,
            set_pen_width,
            set_language,
            set_close_to_tray,
            set_minimise_to_tray,
            minimise,
            set_bar_shape,
            reset_bar,
            set_card_shape,
            toggle_marks,
            legacy_name,
            system_accent,
            toggle_note_list,
            save_note,
            delete_note,
            undo_stroke,
            drop_note,
            go_to_note,
            send_notes,
            approve,
            save_notes_file,
            set_up_desk,
            open_desk,
            show_desk,
            close_desk,
            remove_desk,
            open_url,
            check_for_update,
        ])
        .build(context)
        .expect("the KnightSight window could not start")
        .run(|handle, event| {
            if let RunEvent::Exit = event
                && let Some(shell) = handle.try_state::<Arc<Shell>>()
            {
                shell.quit();
            }
        });
    ExitCode::SUCCESS
}
