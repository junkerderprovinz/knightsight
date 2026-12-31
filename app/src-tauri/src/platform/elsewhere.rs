//! The platform where the core has no desk yet: nothing can be shared, so the panel answers
//! the assistant's notes requests and refuses the rest, and the own desk is unsupported.

use std::path::PathBuf;
use std::process::Command;
use std::sync::Mutex;
use std::sync::mpsc::Receiver;

use knightsight_app_core::keys::Hotkey;
use knightsight_app_core::lang::Lang;
use knightsight_app_core::legacy::Legacy;
use knightsight_app_core::notes::Shot;
use knightsight_app_core::rounds::Rounds;
use knightsight_app_core::snapshot::{Desk, Missing};
use knightsight_app_core::{DeskEvent, DeskTrouble, Picture};
use knightsight_desk::geometry::Rect;
use knightsight_desk::{Look, Refusal, answer};
use knightsight_overlay::{Overlay, Share};
use knightsight_protocol::Reply;
use tauri::WebviewWindow;

pub struct Platform;

/// Stands in for a desk where there is none, so the request loop can be asked at all.
enum NoDesk {}

impl knightsight_desk::Desk for NoDesk {
    fn look(&mut self) -> Result<Look, Refusal> {
        match *self {}
    }

    fn act(&mut self, _: &knightsight_desk::Action) -> Result<String, Refusal> {
        match *self {}
    }
}

impl Platform {
    pub fn new(_overlay: Overlay) -> Self {
        Platform
    }

    pub fn webview_ready() -> bool {
        true
    }

    pub fn lang() -> Lang {
        std::env::var("LANG").map_or(Lang::En, |tag| Lang::of(&tag))
    }

    pub fn folder() -> Option<PathBuf> {
        None
    }

    pub fn legacy() -> Legacy {
        Legacy::default()
    }

    /// The web view names the accent to the page itself, as `AccentColor`.
    pub fn system_accent() -> Option<String> {
        None
    }

    pub fn keep_out_of_pictures(_window: &WebviewWindow) {}

    pub fn window(_handle: isize) -> Option<(String, Rect)> {
        None
    }

    pub fn area(share: Share) -> Rect {
        match share {
            Share::Window(_) => Rect::default(),
            Share::Region(area) => area,
        }
    }

    pub fn density(_share: Share) -> f32 {
        1.0
    }

    pub fn picture(&self, _share: Share, _title: &str) -> Option<Picture> {
        None
    }

    pub fn note_shot(_share: Share) -> Option<Shot> {
        None
    }

    pub fn preview(_share: Share, _width: u32, _height: u32) -> Option<String> {
        None
    }

    pub fn start(&self, _share: Share) {}

    pub fn stop(&self) {}

    pub fn answer(&self, line: &str, rounds: &Mutex<Rounds>, _desk_open: bool) -> Reply {
        let mut rounds = rounds.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        answer::<NoDesk>(line, None, &mut *rounds)
    }

    pub fn take_click(&self) -> Option<(f64, f64)> {
        None
    }

    pub fn serve_pipe(_answer: impl FnMut(&str) -> Reply + Send + 'static, _held: impl FnMut(bool) + Send + 'static) {}

    /// Nothing here waits for a permission the person grants.
    pub fn missing() -> Option<Missing> {
        None
    }

    pub fn desk_state(&self) -> Desk {
        Desk::Unsupported
    }

    pub fn set_up_desk(&self, _owner: &WebviewWindow) -> Result<(), DeskTrouble> {
        Err(DeskTrouble::Other)
    }

    pub fn remove_desk(&self, _owner: &WebviewWindow) -> Result<(), DeskTrouble> {
        Err(DeskTrouble::Other)
    }

    pub fn open_desk(&self, _owner: &WebviewWindow) -> Option<Receiver<DeskEvent>> {
        None
    }

    pub fn show_desk(&self, _visible: bool) {}

    pub fn close_desk(&self) {}

    pub fn first_instance() -> bool {
        true
    }

    pub fn on_second_start(_knocked: impl Fn() + Send + 'static) {}

    /// Shows a window of the panel and gives it the keyboard.
    pub fn show(window: &WebviewWindow) {
        let _ = window.show();
        let _ = window.set_focus();
    }

    pub fn raise(_handle: isize) {}

    pub fn open_url(url: &str) {
        let opener = if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
        let _ = Command::new(opener).arg(url).spawn();
    }
}

pub struct Hotkeys;

impl Hotkeys {
    pub fn start(_pressed: impl Fn(Hotkey) + Send + 'static) -> Hotkeys {
        Hotkeys
    }

    pub fn hold_pinboard(&self, _hold: bool) {}
}
