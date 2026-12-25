// The panel's window. Every command the front end calls is registered here
// under the name app/src/lib/backend/tauri.ts uses. The ones the core crates do
// not serve answer with an error.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use serde_json::{Value, json};

/// The idle state, so the panel opens and shows what it will look like.
#[tauri::command]
fn snapshot() -> Value {
    let desk = if cfg!(windows) { "absent" } else { "unsupported" };
    json!({
        "version": env!("CARGO_PKG_VERSION"),
        "picking": false,
        "target": null,
        "shared": false,
        "working": null,
        "pinboard": {
            "open": false,
            "tool": "mark",
            "colour": "",
            "penWidth": 5,
            "notes": [],
            "listOpen": false,
            "editing": null,
            "sent": null,
            "fetched": false,
            "waiting": 0
        },
        "desk": { "state": desk },
        "error": null,
        "preview": null
    })
}

fn unwired(command: &str) -> Result<(), String> {
    Err(format!("{command} is not wired to the core yet"))
}

macro_rules! unwired {
    ($($name:ident($($arg:ident: $ty:ty),*);)*) => {
        $(
            #[tauri::command]
            #[allow(unused_variables)]
            fn $name($($arg: $ty),*) -> Result<(), String> {
                unwired(stringify!($name))
            }
        )*
    };
}

unwired! {
    pick_target(kind: String);
    cancel_pick();
    start_share();
    stop_share();
    dismiss_error();
    toggle_pinboard();
    set_tool(tool: String);
    set_bar_colour(colour: String);
    set_pen_width(width: f64);
    toggle_note_list();
    save_note(id: u64, text: String, author: String);
    delete_note(id: u64);
    undo_stroke(id: u64);
    drop_note();
    go_to_note(id: u64);
    send_notes();
    approve(with_notes: bool);
    save_notes_file();
    set_up_desk();
    open_desk();
    close_desk();
    remove_desk();
    open_url(url: String);
}

#[tauri::command]
fn check_for_update() -> Result<Option<String>, String> {
    Err("check_for_update is not wired to the core yet".into())
}

fn main() {
    tauri::Builder::default()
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
            close_desk,
            remove_desk,
            open_url,
            check_for_update,
        ])
        .run(tauri::generate_context!())
        .expect("the KnightSight window could not start");
}
