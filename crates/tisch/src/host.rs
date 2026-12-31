//! The window that hosts the Remote Desktop control and connects it to the child session. It
//! runs on a thread of its own, because the control needs a single-threaded apartment with a
//! message loop and the caller's thread may have neither.

use crate::auto;
use crate::creds::{self, Credentials, Secret};
use crate::session::{Event, Machine, Phase, Signal};
use crate::setup::{Rect, Size, fit, park};
use crate::{Error, Options};
use std::cell::RefCell;
use std::sync::Once;
use std::sync::mpsc::{Sender, SyncSender, sync_channel};
use std::thread::{self, JoinHandle};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, HMONITOR, MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MonitorFromWindow};
use windows::Win32::System::Com::{
    COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize, DISPATCH_FLAGS, DISPPARAMS, EXCEPINFO, IConnectionPoint,
    IConnectionPointContainer, IDispatch, IDispatch_Impl, IDispatch_Vtbl, ITypeInfo,
};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::HiDpi::{AdjustWindowRectExForDpi, GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GWL_EXSTYLE, GWL_STYLE, GetMessageW, GetSystemMetrics,
    IDI_APPLICATION, IsIconic, IsWindow, KillTimer, LoadIconW, MSG, PostMessageW, PostQuitMessage, RegisterClassW, SIZE_MINIMIZED,
    SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SW_HIDE, SW_SHOWNOACTIVATE, SWP_FRAMECHANGED, SWP_NOACTIVATE,
    SWP_NOMOVE, SWP_NOZORDER, SWP_SHOWWINDOW, SetForegroundWindow, SetTimer, SetWindowLongPtrW, SetWindowPos, ShowWindow,
    TranslateMessage, WINDOW_EX_STYLE, WINDOW_STYLE, WM_APP, WM_CLOSE, WM_DESTROY, WM_DPICHANGED, WM_SETFOCUS, WM_SIZE, WM_TIMER,
    WNDCLASSW, WS_CAPTION, WS_CHILD, WS_CLIPCHILDREN, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_POPUP, WS_SYSMENU, WS_VISIBLE,
};
use windows::core::{
    BOOL, BSTR, GUID, HRESULT, HSTRING, IUnknown, IUnknown_Vtbl, Interface, PCWSTR, implement, interface, s, w,
};

const RDP_CLSID: &str = "{8B918B82-7985-4C24-89DF-C33AD2BBFBCD}";
const CLASS: PCWSTR = w!("KnightSightDesk");
const WM_SHOW_HOST: u32 = WM_APP + 1;
const WM_FINISH: u32 = WM_APP + 2;
const WM_CLOSE_HOST: u32 = WM_APP + 3;
const CLOSE_TIMER: usize = 1;
const CLOSE_GRACE_MS: u32 = 5000;

const DISPID_ON_LOGIN_COMPLETE: i32 = 0x3;
const DISPID_ON_DISCONNECTED: i32 = 0x4;
const DISPID_ON_FATAL_ERROR: i32 = 0xa;

#[interface("302D8188-0052-4807-806A-362B628F9AC5")]
unsafe trait IMsRdpExtendedSettings: IUnknown {
    fn put_property(&self, name: *const u16, value: *const VARIANT) -> HRESULT;
}

/// The control's event dispinterface. Its connection point asks for this IID, not for
/// IDispatch, before it accepts a sink.
#[interface("336D5562-EFA8-482E-8CB3-C5C0FC7A7DB6")]
unsafe trait IMsTscAxEvents: IDispatch {}

pub struct Host {
    window: isize,
    thread: JoinHandle<()>,
}

impl Host {
    pub fn start(owner: HWND, options: Options, events: Sender<Event>) -> Result<Host, Error> {
        let owner = owner.0 as isize;
        let (ready, window) = sync_channel(1);
        let thread = thread::Builder::new()
            .name("knightsight-desk".into())
            .spawn(move || run(HWND(owner as _), options, events, ready))
            .map_err(Error::Io)?;
        let window = window.recv().map_err(|_| Error::HostFailed)??;
        Ok(Host { window, thread })
    }

    pub fn is_running(&self) -> bool {
        !self.thread.is_finished()
    }

    pub fn close(&self) {
        self.post(WM_CLOSE_HOST, 0);
    }

    pub fn show(&self, visible: bool) {
        self.post(WM_SHOW_HOST, visible as usize);
    }

    fn post(&self, message: u32, wparam: usize) {
        // Fails only once the window is gone, and then there is nothing left to tell it.
        let _ = unsafe { PostMessageW(Some(HWND(self.window as _)), message, WPARAM(wparam), LPARAM(0)) };
    }
}

struct State {
    window: HWND,
    /// The panel's window, whose screen the desk is shown on.
    owner: HWND,
    /// The child that hosts the control and fills the window.
    view: HWND,
    shown: bool,
    size: Size,
    machine: Machine,
    events: Sender<Event>,
    control: Option<IDispatch>,
    advice: Option<(IConnectionPoint, u32)>,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

fn with_state<R>(f: impl FnOnce(&mut State) -> R) -> Option<R> {
    STATE.with_borrow_mut(|state| state.as_mut().map(f))
}

/// Feeds one signal to the machine, passes its event on and lets the window go once the
/// connection is over.
fn signal(signal: Signal) {
    with_state(|state| {
        let event = state.machine.handle(signal);
        if let Some(event) = event {
            let _ = state.events.send(event);
            if state.machine.phase() == Phase::Idle {
                let _ = unsafe { PostMessageW(Some(state.window), WM_FINISH, WPARAM(0), LPARAM(0)) };
            }
        }
    });
}

fn phase() -> Phase {
    with_state(|state| state.machine.phase()).unwrap_or(Phase::Idle)
}

fn view() -> Option<HWND> {
    with_state(|state| state.view).filter(|view| !view.is_invalid())
}

fn control() -> Option<IDispatch> {
    with_state(|state| state.control.clone()).flatten()
}

fn run(owner: HWND, options: Options, events: Sender<Event>, ready: SyncSender<Result<isize, Error>>) {
    if let Err(err) = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.ok() {
        let _ = ready.send(Err(err.into()));
        return;
    }
    let window = match create_frame(options.size, &options.caption) {
        Ok(window) => window,
        Err(err) => {
            let _ = ready.send(Err(err.into()));
            unsafe { CoUninitialize() };
            return;
        }
    };
    let _ = ready.send(Ok(window.0 as isize));
    STATE.set(Some(State {
        window,
        owner,
        view: HWND::default(),
        shown: false,
        size: options.size,
        machine: Machine::default(),
        events,
        control: None,
        advice: None,
    }));
    signal(Signal::Open);
    if let Err(err) = connect(owner, window, &options) {
        let code = match err {
            Error::Windows(err) => err.code().0,
            _ => 0,
        };
        signal(Signal::FatalError(code));
    }
    pump(window);
    STATE.set(None);
    unsafe { CoUninitialize() };
}

/// Runs until the window is gone. The credential prompt and the control run loops of their own,
/// and a window destroyed inside one of them leaves no WM_QUIT for this one.
fn pump(window: HWND) {
    let mut msg = MSG::default();
    while unsafe { IsWindow(Some(window)) }.as_bool() && unsafe { GetMessageW(&mut msg, None, 0, 0) }.as_bool() {
        unsafe {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

fn connect(owner: HWND, window: HWND, options: &Options) -> Result<(), Error> {
    let user = creds::user_name()?;
    let Some(credentials) = creds::prompt(owner, &user, &options.caption, &options.message)? else {
        signal(Signal::PromptCancelled);
        return Ok(());
    };
    if phase() != Phase::Prompting {
        return Ok(());
    }
    let (view, control) = embed(window, options.size)?;
    let rdp = configure(&control, &credentials, options.size)?;
    drop(credentials);
    let advice = advise(&control)?;
    with_state(|state| {
        state.view = view;
        state.control = Some(rdp.clone());
        state.advice = Some(advice);
    });
    place(window, parked(options.size), false);
    signal(Signal::Credentials);
    auto::call(&rdp, "Connect", &[])?;
    Ok(())
}

fn create_frame(size: Size, caption: &str) -> windows::core::Result<HWND> {
    let instance = unsafe { GetModuleHandleW(None) }?;
    static REGISTER: Once = Once::new();
    REGISTER.call_once(|| {
        // An app's own icon goes by the same number as the system's stock one.
        let icon = unsafe { LoadIconW(Some(instance.into()), IDI_APPLICATION) }.unwrap_or_default();
        let class = WNDCLASSW { lpfnWndProc: Some(window_proc), hInstance: instance.into(), hIcon: icon, lpszClassName: CLASS, ..Default::default() };
        unsafe { RegisterClassW(&class) };
    });
    let rect = parked(size);
    let (style, ex_style) = dress(false);
    unsafe {
        CreateWindowExW(
            ex_style,
            CLASS,
            &HSTRING::from(caption),
            style,
            rect.left,
            rect.top,
            rect.width as i32,
            rect.height as i32,
            None,
            None,
            Some(instance.into()),
            None,
        )
    }
}

/// Hosts the control through ATL's AtlAxWin window class, which brings the OLE container the
/// control expects.
fn embed(window: HWND, size: Size) -> windows::core::Result<(HWND, IUnknown)> {
    type AtlAxWinInit = unsafe extern "system" fn() -> BOOL;
    type AtlAxGetControl = unsafe extern "system" fn(HWND, *mut *mut core::ffi::c_void) -> HRESULT;
    unsafe {
        let atl = LoadLibraryExW(w!("atl.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32)?;
        let init = GetProcAddress(atl, s!("AtlAxWinInit")).ok_or_else(windows::core::Error::from_thread)?;
        let get_control = GetProcAddress(atl, s!("AtlAxGetControl")).ok_or_else(windows::core::Error::from_thread)?;
        let init: AtlAxWinInit = core::mem::transmute(init);
        let get_control: AtlAxGetControl = core::mem::transmute(get_control);
        init().ok()?;
        let child = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("AtlAxWin"),
            &HSTRING::from(RDP_CLSID),
            WS_CHILD | WS_VISIBLE,
            0,
            0,
            size.width as i32,
            size.height as i32,
            Some(window),
            None,
            Some(GetModuleHandleW(None)?.into()),
            None,
        )?;
        let mut raw = core::ptr::null_mut();
        get_control(child, &mut raw).ok()?;
        Ok((child, IUnknown::from_raw(raw)))
    }
}

fn configure(control: &IUnknown, credentials: &Credentials, size: Size) -> Result<IDispatch, Error> {
    let rdp: IDispatch = control.cast()?;
    auto::put(&rdp, "Server", &"localhost".into())?;
    auto::put(&rdp, "UserName", &credentials.user.as_str().into())?;
    if !credentials.domain.is_empty() {
        auto::put(&rdp, "Domain", &credentials.domain.as_str().into())?;
    }
    auto::put(&rdp, "DesktopWidth", &(size.width as i32).into())?;
    auto::put(&rdp, "DesktopHeight", &(size.height as i32).into())?;

    let advanced = auto::get_object(&rdp, "AdvancedSettings9")?;
    auto::put(&advanced, "EnableCredSspSupport", &true.into())?;
    // The child session is this machine, so there is no server identity to check.
    auto::put(&advanced, "AuthenticationLevel", &0u32.into())?;
    auto::put(&advanced, "GrabFocusOnConnect", &false.into())?;
    // The window is smaller than the session on a small screen.
    auto::put(&advanced, "SmartSizing", &true.into())?;
    put_secret(&advanced, "ClearTextPassword", &credentials.password)?;

    let extended: IMsRdpExtendedSettings = control.cast()?;
    let name = BSTR::from("ConnectToChildSession");
    unsafe { extended.put_property(name.as_ptr(), &VARIANT::from(true)) }.ok()?;
    Ok(rdp)
}

/// Puts the password into the control and wipes the copy it was passed in.
fn put_secret(object: &IDispatch, name: &str, secret: &Secret) -> windows::core::Result<()> {
    let value = VARIANT::from(BSTR::from_wide(secret.as_wide()));
    let result = auto::put(object, name, &value);
    let raw: *mut u16 = unsafe { core::mem::transmute_copy(&*value.Anonymous.Anonymous.Anonymous.bstrVal) };
    creds::scrub(raw, secret.as_wide().len());
    result
}

fn advise(control: &IUnknown) -> windows::core::Result<(IConnectionPoint, u32)> {
    let container: IConnectionPointContainer = control.cast()?;
    let point = unsafe { container.FindConnectionPoint(&IMsTscAxEvents::IID) }?;
    let sink: IUnknown = Events.into();
    let cookie = unsafe { point.Advise(&sink) }?;
    Ok((point, cookie))
}

fn parked(size: Size) -> Rect {
    let metric = |index| unsafe { GetSystemMetrics(index) };
    let screens = Rect {
        left: metric(SM_XVIRTUALSCREEN),
        top: metric(SM_YVIRTUALSCREEN),
        width: metric(SM_CXVIRTUALSCREEN) as u32,
        height: metric(SM_CYVIRTUALSCREEN) as u32,
    };
    park(screens, size)
}

/// The window's styles. Shown it is a window like any other, except that it has no minimize
/// button. Parked it has no frame and never takes the focus.
fn dress(shown: bool) -> (WINDOW_STYLE, WINDOW_EX_STYLE) {
    if shown {
        (WS_CAPTION | WS_SYSMENU | WS_CLIPCHILDREN, WINDOW_EX_STYLE(0))
    } else {
        (WS_POPUP | WS_CLIPCHILDREN, WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE)
    }
}

fn show(window: HWND, visible: bool) {
    let Some((owner, size)) = with_state(|state| {
        let changed = state.shown != visible;
        state.shown = visible;
        changed.then_some((state.owner, state.size))
    })
    .flatten() else {
        return;
    };
    if visible {
        let monitor = unsafe { MonitorFromWindow(owner, MONITOR_DEFAULTTOPRIMARY) };
        place(window, fitted(monitor, size), true);
        let _ = unsafe { SetForegroundWindow(window) };
    } else {
        // A minimized window stays minimized through a move.
        if unsafe { IsIconic(window) }.as_bool() {
            let _ = unsafe { ShowWindow(window, SW_SHOWNOACTIVATE) };
        }
        place(window, parked(size), false);
    }
    with_state(|state| {
        let _ = state.events.send(Event::Shown(visible));
    });
}

/// Hides the window for the change, because the taskbar notices new styles only then and the
/// keyboard goes on to the next window.
fn place(window: HWND, rect: Rect, shown: bool) {
    let (style, ex_style) = dress(shown);
    let flags = SWP_FRAMECHANGED | SWP_NOACTIVATE | SWP_NOZORDER | SWP_SHOWWINDOW;
    unsafe {
        let _ = ShowWindow(window, SW_HIDE);
        SetWindowLongPtrW(window, GWL_STYLE, style.0 as isize);
        SetWindowLongPtrW(window, GWL_EXSTYLE, ex_style.0 as isize);
        let _ = SetWindowPos(window, None, rect.left, rect.top, rect.width as i32, rect.height as i32, flags);
    }
}

/// Keeps the session at its size when the title bar grows or shrinks with the scale of the
/// screen the window was moved to.
fn refit(window: HWND) {
    let Some(size) = with_state(|state| state.shown.then_some(state.size)).flatten() else { return };
    let rect = fitted(unsafe { MonitorFromWindow(window, MONITOR_DEFAULTTOPRIMARY) }, size);
    let flags = SWP_NOMOVE | SWP_NOACTIVATE | SWP_NOZORDER;
    let _ = unsafe { SetWindowPos(window, None, 0, 0, rect.width as i32, rect.height as i32, flags) };
}

fn fitted(monitor: HMONITOR, size: Size) -> Rect {
    let (style, ex_style) = dress(true);
    let (mut dpi, mut same) = (96, 96);
    let mut frame = RECT::default();
    unsafe {
        let _ = GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut same);
        let _ = AdjustWindowRectExForDpi(&mut frame, style, false, ex_style, dpi);
    }
    let frame = Size { width: (frame.right - frame.left) as u32, height: (frame.bottom - frame.top) as u32 };
    fit(work_area(monitor), frame, size)
}

/// The part of a screen the taskbar leaves free.
fn work_area(monitor: HMONITOR) -> Rect {
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    let _ = unsafe { GetMonitorInfoW(monitor, &mut info) };
    let work = info.rcWork;
    Rect { left: work.left, top: work.top, width: (work.right - work.left) as u32, height: (work.bottom - work.top) as u32 }
}

fn begin_close(window: HWND) {
    signal(Signal::Close);
    match phase() {
        Phase::Closing => {
            if let Some(rdp) = control() {
                let _ = auto::call(&rdp, "Disconnect", &[]);
            }
            unsafe { SetTimer(Some(window), CLOSE_TIMER, CLOSE_GRACE_MS, None) };
        }
        Phase::Idle => {
            let _ = unsafe { DestroyWindow(window) };
        }
        _ => {}
    }
}

fn tear_down() {
    let advice = with_state(|state| {
        state.control = None;
        state.advice.take()
    })
    .flatten();
    if let Some((point, cookie)) = advice {
        let _ = unsafe { point.Unadvise(cookie) };
    }
    signal(Signal::HostGone);
}

extern "system" fn window_proc(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match message {
        WM_CLOSE_HOST => begin_close(window),
        WM_CLOSE => show(window, false),
        WM_SHOW_HOST => show(window, wparam.0 != 0),
        // Input inside the session stops while the window is minimized.
        WM_SIZE if wparam.0 == SIZE_MINIMIZED as usize => {
            let _ = unsafe { PostMessageW(Some(window), WM_SHOW_HOST, WPARAM(0), LPARAM(0)) };
        }
        WM_SIZE => {
            if let Some(view) = view() {
                let (width, height) = (lparam.0 as i32 & 0xffff, lparam.0 as i32 >> 16);
                let _ = unsafe { SetWindowPos(view, None, 0, 0, width, height, SWP_NOACTIVATE | SWP_NOZORDER) };
            }
        }
        WM_SETFOCUS => {
            if let Some(view) = view() {
                let _ = unsafe { SetFocus(Some(view)) };
            }
        }
        WM_DPICHANGED => refit(window),
        WM_FINISH => {
            let _ = unsafe { DestroyWindow(window) };
        }
        WM_TIMER if wparam.0 == CLOSE_TIMER => unsafe {
            let _ = KillTimer(Some(window), CLOSE_TIMER);
            let _ = DestroyWindow(window);
        },
        WM_DESTROY => {
            tear_down();
            unsafe { PostQuitMessage(0) };
        }
        _ => return unsafe { DefWindowProcW(window, message, wparam, lparam) },
    }
    LRESULT(0)
}

#[implement(IMsTscAxEvents)]
struct Events;

impl IMsTscAxEvents_Impl for Events_Impl {}

impl IDispatch_Impl for Events_Impl {
    fn GetTypeInfoCount(&self) -> windows::core::Result<u32> {
        Ok(0)
    }

    fn GetTypeInfo(&self, _index: u32, _lcid: u32) -> windows::core::Result<ITypeInfo> {
        Err(windows::Win32::Foundation::E_NOTIMPL.into())
    }

    fn GetIDsOfNames(&self, _: *const GUID, _: *const PCWSTR, _: u32, _: u32, _: *mut i32) -> windows::core::Result<()> {
        Err(windows::Win32::Foundation::E_NOTIMPL.into())
    }

    fn Invoke(
        &self,
        id: i32,
        _riid: *const GUID,
        _lcid: u32,
        _flags: DISPATCH_FLAGS,
        params: *const DISPPARAMS,
        _result: *mut VARIANT,
        _exception: *mut EXCEPINFO,
        _arg_error: *mut u32,
    ) -> windows::core::Result<()> {
        let first = || unsafe {
            let params = params.as_ref()?;
            (params.cArgs > 0).then(|| i32::try_from(&*params.rgvarg.add(params.cArgs as usize - 1)).ok()).flatten()
        };
        match id {
            DISPID_ON_LOGIN_COMPLETE => signal(Signal::LoginComplete),
            DISPID_ON_DISCONNECTED => {
                let code = first().unwrap_or(0);
                let (extended, detail) = disconnect_details(code);
                signal(Signal::Disconnected { code, extended, detail });
            }
            DISPID_ON_FATAL_ERROR => signal(Signal::FatalError(first().unwrap_or(0))),
            _ => {}
        }
        Ok(())
    }
}

fn disconnect_details(code: i32) -> (i32, Option<String>) {
    let Some(rdp) = control() else { return (0, None) };
    let extended = auto::get(&rdp, "ExtendedDisconnectReason").ok().and_then(|v| i32::try_from(&v).ok()).unwrap_or(0);
    let detail = auto::call(&rdp, "GetErrorDescription", &[(code as u32).into(), extended.into()])
        .ok()
        .and_then(|v| BSTR::try_from(&v).ok())
        .map(|text| text.to_string())
        .filter(|text| !text.is_empty());
    (extended, detail)
}

#[cfg(test)]
mod tests;
