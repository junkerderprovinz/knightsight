//! The platform on Windows: the share's desk behind the named pipe, its pictures, the own desk
//! in a child session, the global shortcuts and the one panel that may run.

use std::env;
use std::path::PathBuf;
use std::sync::mpsc;
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;

use knightsight_app_core::instance;
use knightsight_app_core::keys::Hotkey;
use knightsight_app_core::lang::Lang;
use knightsight_app_core::legacy::Legacy;
use knightsight_app_core::notes::Shot;
use knightsight_app_core::rounds::Rounds;
use knightsight_app_core::snapshot::{Desk, Missing};
#[cfg(desk_helper)]
use knightsight_app_core::unpack::unpack;
use knightsight_app_core::{DeskEvent, DeskTrouble, Picture, picture};
use knightsight_desk::geometry::Rect;
use knightsight_desk::win32::{self, WindowsDesk};
use knightsight_desk::{Share as Shared, answer, for_own_desk};
use knightsight_overlay::{Overlay, Share};
use knightsight_protocol::Reply;
use knightsight_tisch::Options;
use tauri::WebviewWindow;
use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError, HWND, LPARAM, WPARAM};
use windows::Win32::Globalization::{GetUserDefaultUILanguage, LCIDToLocaleName};
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RRF_RT_REG_SZ, RegGetValueW};
use windows::Win32::System::Threading::{CreateMutexW, GetCurrentThreadId};
use windows::Win32::UI::Input::KeyboardAndMouse::{HOT_KEY_MODIFIERS, RegisterHotKey, UnregisterHotKey};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{
    GetMessageW, IDYES, MB_ICONWARNING, MB_YESNO, MSG, MessageBoxW, PM_NOREMOVE, PeekMessageW, PostThreadMessageW, SW_SHOWNORMAL, WM_APP, WM_HOTKEY,
};
use windows::core::{HSTRING, PCWSTR, w};

/// The longest name Windows gives a locale.
const LOCALE_NAME: usize = 85;

const WEBVIEW2_DOWNLOAD: &str = "https://developer.microsoft.com/microsoft-edge/webview2/";

/// The desk helper built for this exe by app/scripts/desk-helper.mjs, carried inside it.
#[cfg(desk_helper)]
const DESK_HELPER: &[u8] = include_bytes!(env!("KNIGHTSIGHT_DESK_HELPER"));

pub struct Platform {
    overlay: Overlay,
    share: Arc<Mutex<Option<Shared<WindowsDesk>>>>,
    desk: Mutex<knightsight_tisch::Desk>,
    /// The knightsight-desk-helper binary, which does what needs elevation.
    helper: PathBuf,
}

impl Platform {
    pub fn new(overlay: Overlay) -> Self {
        win32::become_dpi_aware();
        let helper = desk_helper();
        let platform = Platform { overlay, share: Arc::default(), desk: Mutex::new(knightsight_tisch::Desk::new(&helper)), helper };
        // A desk set up earlier runs the helper from its logon task, so an update replaces it now.
        if platform.helper.exists() {
            let _ = platform.unpack_helper();
        }
        platform
    }

    fn unpack_helper(&self) -> Result<(), DeskTrouble> {
        #[cfg(desk_helper)]
        unpack(&self.helper, DESK_HELPER).map_err(|_| DeskTrouble::Other)?;
        Ok(())
    }

    /// Whether WebView2 is there to draw the panel. Without it the panel cannot show, so a
    /// message box says what is missing and offers Microsoft's download page.
    pub fn webview_ready() -> bool {
        if tauri::webview_version().is_ok() {
            return true;
        }
        let answer = unsafe { MessageBoxW(None, &HSTRING::from(Self::lang().no_webview()), w!("KnightSight"), MB_YESNO | MB_ICONWARNING) };
        if answer == IDYES {
            Self::open_url(WEBVIEW2_DOWNLOAD);
        }
        false
    }

    pub fn lang() -> Lang {
        let mut name = [0u16; LOCALE_NAME];
        let length = unsafe { LCIDToLocaleName(u32::from(GetUserDefaultUILanguage()), Some(&mut name), 0) };
        Lang::of(&String::from_utf16_lossy(&name[..usize::try_from(length).unwrap_or_default()]))
    }

    /// Where 1.x kept its notes and rounds, so they carry over.
    pub fn folder() -> Option<PathBuf> {
        env::var_os("LOCALAPPDATA").map(|local| PathBuf::from(local).join("KnightSight"))
    }

    /// What 1.x kept for the person.
    pub fn legacy() -> Legacy {
        Legacy { bar_colour: saved(w!("BarColour")), pen_width: saved(w!("PenWidth")), author: saved(w!("Author")) }
    }

    /// The accent picked under Personalisation, which Windows keeps for its title bars.
    pub fn system_accent() -> Option<String> {
        let mut abgr = 0u32;
        let mut size = size_of::<u32>() as u32;
        let key = w!(r"Software\Microsoft\Windows\DWM");
        unsafe { RegGetValueW(HKEY_CURRENT_USER, key, w!("AccentColor"), RRF_RT_REG_DWORD, None, Some((&raw mut abgr).cast()), Some(&mut size)) }.ok().ok()?;
        Some(hex(abgr))
    }

    /// Leaves one of the app's windows out of the pictures of the screen the assistant gets.
    pub fn keep_out_of_pictures(window: &WebviewWindow) {
        win32::keep_out_of_pictures(hwnd(window).0 as isize);
    }

    fn slot(&self) -> MutexGuard<'_, Option<Shared<WindowsDesk>>> {
        self.share.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn desk_for(share: Share, overlay: impl knightsight_desk::Overlay + 'static) -> WindowsDesk {
        match share {
            Share::Window(handle) => WindowsDesk::window(handle, overlay),
            Share::Region(area) => WindowsDesk::region(area, String::new(), overlay),
        }
    }

    /// A window's title and place, `None` once it has closed.
    pub fn window(handle: isize) -> Option<(String, Rect)> {
        let desk = WindowsDesk::window(handle, ());
        (!desk.is_gone()).then(|| (desk.title(), desk.area()))
    }

    /// Where the share lies on the screen.
    pub fn area(share: Share) -> Rect {
        Self::desk_for(share, ()).area()
    }

    /// How many of the share's pixels make one unit of its notes.
    pub fn density(share: Share) -> f32 {
        Self::desk_for(share, ()).density()
    }

    /// The share as it looks, with the overlay stepping aside for a region so the notes go out
    /// without the pinboard on them.
    pub fn picture(&self, share: Share, title: &str) -> Option<Picture> {
        let desk = Self::desk_for(share, self.overlay.clone());
        let shot = desk.shot().ok()?;
        let shot = picture::from_rgb(shot.width, shot.height, shot.pixels)?;
        Some(Picture { shot: Arc::new(shot), density: desk.density(), title: if let Share::Window(_) = share { desk.title() } else { title.to_owned() } })
    }

    /// A window as it looks when a note is begun on it. A region has none, as the pinboard
    /// lies over it.
    pub fn note_shot(share: Share) -> Option<Shot> {
        let Share::Window(_) = share else { return None };
        let shot = Self::desk_for(share, ()).shot().ok()?;
        picture::from_rgb(shot.width, shot.height, shot.pixels).map(Arc::new)
    }

    /// The share for the panel's preview, taken as it is, frame and all, as a data URL that
    /// fits into a box of this size. A hidden window keeps the preview it had.
    pub fn preview(share: Share, width: u32, height: u32) -> Option<String> {
        let desk = Self::desk_for(share, ());
        // A shot brings a minimized window back, which a preview must not do.
        if desk.is_hidden() {
            return None;
        }
        let shot = desk.shot().ok()?;
        picture::from_rgb(shot.width, shot.height, shot.pixels).map(|shot| picture::preview(&shot, width, height))
    }

    pub fn start(&self, share: Share) {
        *self.slot() = Some(Shared::new(Self::desk_for(share, self.overlay.clone())));
    }

    pub fn stop(&self) {
        *self.slot() = None;
    }

    /// The reply to one request line. While the own desk is open and nothing on the screen is
    /// shared, the desk answers it, without either lock held, since that may take a while.
    pub fn answer(&self, line: &str, rounds: &Mutex<Rounds>, desk_open: bool) -> Reply {
        let mut share = self.slot();
        if for_own_desk(line, share.is_some(), desk_open) {
            drop(share);
            return knightsight_tisch::Desk::relay(line);
        }
        let mut rounds = rounds.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        answer(line, share.as_mut(), &mut *rounds)
    }

    /// Where the assistant's last click went on the share, told once.
    pub fn take_click(&self) -> Option<(f64, f64)> {
        self.slot().as_mut().and_then(Shared::take_click)
    }

    pub fn serve_pipe(answer: impl FnMut(&str) -> Reply + Send + 'static, held: impl FnMut(bool) + Send + 'static) {
        thread::spawn(move || win32::serve_pipe(answer, held));
    }

    fn lock_desk(&self) -> MutexGuard<'_, knightsight_tisch::Desk> {
        self.desk.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Nothing here waits for a permission the person grants.
    pub fn missing() -> Option<Missing> {
        None
    }

    pub fn desk_state(&self) -> Desk {
        self.lock_desk().status().map_or(Desk::Absent, Desk::from)
    }

    /// Switches child sessions on through the UAC prompt and waits for the answer.
    pub fn set_up_desk(&self, owner: &WebviewWindow) -> Result<(), DeskTrouble> {
        self.unpack_helper()?;
        knightsight_tisch::Desk::new(&self.helper).enable(hwnd(owner)).map_err(|e| DeskTrouble::from(&e))
    }

    pub fn remove_desk(&self, owner: &WebviewWindow) -> Result<(), DeskTrouble> {
        self.unpack_helper()?;
        knightsight_tisch::Desk::new(&self.helper).disable(hwnd(owner)).map_err(|e| DeskTrouble::from(&e))
    }

    /// Asks for the Windows password and connects the child session. The iterator waits for
    /// what becomes of it.
    pub fn open_desk(&self, owner: &WebviewWindow) -> Option<impl Iterator<Item = DeskEvent> + Send + use<>> {
        let lang = Lang::spoken();
        let options = Options { caption: lang.desk_title().into(), message: lang.desk_password().into(), ..Options::default() };
        let events = self.lock_desk().open(hwnd(owner), options).ok()?;
        Some(events.into_iter().filter_map(|event| DeskEvent::of(&event)))
    }

    pub fn show_desk(&self, visible: bool) {
        self.lock_desk().show(visible);
    }

    /// Signs the child session out, which ends whatever runs in it. Where the desk was never
    /// set up, such a session belongs to another program.
    pub fn close_desk(&self) {
        if self.helper.exists() {
            let _ = self.lock_desk().end();
        }
    }

    /// Holds the panel's mutex for as long as the process runs. When another panel holds it,
    /// that one comes forward and this start ends.
    pub fn first_instance() -> bool {
        let taken = unsafe { CreateMutexW(None, true, &HSTRING::from(instance::MUTEX)) }.is_ok() && unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
        if taken && let Some(panel) = win32::find_window(instance::is_panel) {
            win32::raise(panel);
        }
        !taken
    }

    /// The second start raises the panel itself.
    pub fn on_second_start(_knocked: impl Fn() + Send + 'static) {}

    /// Shows a window of the panel and gives it the keyboard.
    pub fn show(window: &WebviewWindow) {
        let _ = window.show();
        let _ = window.set_focus();
    }

    pub fn raise(handle: isize) {
        win32::raise(handle);
    }

    pub fn open_url(url: &str) {
        let _ = unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(url), None, None, SW_SHOWNORMAL) };
    }
}

/// The colour of a registry value that keeps red in its lowest byte.
fn hex(abgr: u32) -> String {
    let [red, green, blue, _] = abgr.to_le_bytes();
    format!("#{red:02X}{green:02X}{blue:02X}")
}

// 1.x wrote every value as a string under HKCU\Software\KnightSight.
fn saved(name: PCWSTR) -> Option<String> {
    let key = w!(r"Software\KnightSight");
    let mut size = 0u32;
    unsafe { RegGetValueW(HKEY_CURRENT_USER, key, name, RRF_RT_REG_SZ, None, None, Some(&mut size)) }.ok().ok()?;
    let mut text = vec![0u16; (size as usize).div_ceil(2)];
    unsafe { RegGetValueW(HKEY_CURRENT_USER, key, name, RRF_RT_REG_SZ, None, Some(text.as_mut_ptr().cast()), Some(&mut size)) }.ok().ok()?;
    let end = text.iter().position(|&c| c == 0).unwrap_or(text.len());
    Some(String::from_utf16_lossy(&text[..end]))
}

/// A release carries the helper and writes it into the data folder, where the logon task finds
/// it whichever folder the exe starts from. A build without it looks beside the exe.
fn desk_helper() -> PathBuf {
    #[cfg(desk_helper)]
    if let Some(folder) = Platform::folder() {
        return folder.join("desk").join("knightsight-desk-helper.exe");
    }
    env::current_exe().ok().and_then(|exe| exe.parent().map(|dir| dir.join("knightsight-desk-helper.exe"))).unwrap_or_default()
}

fn hwnd(window: &WebviewWindow) -> HWND {
    window.hwnd().unwrap_or_default()
}

const HOLD_PINBOARD: u32 = WM_APP;

/// The thread that holds the global shortcuts and hears them pressed.
pub struct Hotkeys {
    thread: u32,
}

impl Hotkeys {
    pub fn start(pressed: impl Fn(Hotkey) + Send + 'static) -> Hotkeys {
        let (tell, told) = mpsc::channel();
        thread::spawn(move || {
            let mut message = MSG::default();
            // A thread gets its message queue with the first look into it, and only then can
            // the hold requests be posted to it.
            let _ = unsafe { PeekMessageW(&mut message, None, 0, 0, PM_NOREMOVE) };
            register(Hotkey::StopShare);
            let _ = tell.send(unsafe { GetCurrentThreadId() });
            while unsafe { GetMessageW(&mut message, None, 0, 0) }.as_bool() {
                match message.message {
                    WM_HOTKEY => {
                        if let Some(key) = Hotkey::of(message.wParam.0 as i32) {
                            pressed(key);
                        }
                    }
                    HOLD_PINBOARD if message.wParam.0 != 0 => register(Hotkey::Pinboard),
                    HOLD_PINBOARD => {
                        let _ = unsafe { UnregisterHotKey(None, Hotkey::Pinboard.id()) };
                    }
                    _ => {}
                }
            }
        });
        Hotkeys { thread: told.recv().unwrap_or_default() }
    }

    pub fn hold_pinboard(&self, hold: bool) {
        let _ = unsafe { PostThreadMessageW(self.thread, HOLD_PINBOARD, WPARAM(usize::from(hold)), LPARAM(0)) };
    }
}

// Keys another program holds already stay with it, and the shortcut is missing, as in 1.x.
fn register(key: Hotkey) {
    let _ = unsafe { RegisterHotKey(None, key.id(), HOT_KEY_MODIFIERS(key.modifiers()), key.key()) };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_accent_reads_red_from_the_lowest_byte() {
        assert_eq!(hex(0xFFD4_7800), "#0078D4");
    }
}
