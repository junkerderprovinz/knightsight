use super::*;
use crate::session::DisconnectReason;
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;
use windows::Win32::Foundation::GENERIC_ALL;
use windows::Win32::System::StationsAndDesktops::{CreateDesktopW, DESKTOP_CONTROL_FLAGS, SetThreadDesktop};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::GetFocus;
use windows::Win32::UI::WindowsAndMessaging::{
    GetClientRect, GetWindowLongPtrW, GetWindowRect, PM_REMOVE, PeekMessageW, SW_MINIMIZE, SendMessageW,
};

const SESSION: Size = Size { width: 1280, height: 800 };

/// Runs a test on a desktop nobody looks at, so its windows neither show up nor take the focus.
fn unseen(test: impl FnOnce(HWND, HWND, Receiver<Event>) + Send + 'static) {
    let run = move || {
        let name = HSTRING::from(format!("KnightSightTest{}", unsafe { GetCurrentThreadId() }));
        let desktop = unsafe { CreateDesktopW(&name, None, None, DESKTOP_CONTROL_FLAGS(0), GENERIC_ALL.0, None) }.unwrap();
        unsafe { SetThreadDesktop(desktop) }.unwrap();
        let window = create_frame(SESSION, "KnightSight: Own desk").unwrap();
        let view = unsafe { CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), None, WS_CHILD | WS_VISIBLE, 0, 0, 1280, 800, Some(window), None, None, None) }.unwrap();
        let (events, told) = channel();
        let state = State { window, owner: HWND::default(), view, shown: false, size: SESSION, machine: Machine::default(), events, control: None, advice: None };
        STATE.set(Some(state));
        place(window, parked(SESSION), false);
        test(window, view, told);
        let _ = unsafe { DestroyWindow(window) };
        STATE.set(None);
    };
    thread::spawn(run).join().unwrap();
}

fn drain() {
    let mut msg = MSG::default();
    while unsafe { PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE) }.as_bool() {
        unsafe { DispatchMessageW(&msg) };
    }
}

fn outer(window: HWND) -> RECT {
    let mut rect = RECT::default();
    unsafe { GetWindowRect(window, &mut rect) }.unwrap();
    rect
}

fn inner(window: HWND) -> (i32, i32) {
    let mut rect = RECT::default();
    unsafe { GetClientRect(window, &mut rect) }.unwrap();
    (rect.right, rect.bottom)
}

fn has(window: HWND, style: WINDOW_STYLE) -> bool {
    WINDOW_STYLE(unsafe { GetWindowLongPtrW(window, GWL_STYLE) } as u32).contains(style)
}

#[track_caller]
fn assert_parked(window: HWND) {
    let spot = parked(SESSION);
    let rect = outer(window);
    assert_eq!((rect.left, rect.top), (spot.left, spot.top));
    assert_eq!(inner(window), (1280, 800));
    assert!(!has(window, WS_CAPTION));
    let ex_style = WINDOW_EX_STYLE(unsafe { GetWindowLongPtrW(window, GWL_EXSTYLE) } as u32);
    assert!(ex_style.contains(WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW));
    // IsWindowVisible also asks whether the desktop is on the screen, which this one never is.
    assert!(has(window, WS_VISIBLE));
    assert!(!unsafe { IsIconic(window) }.as_bool());
}

#[test]
fn a_host_starts_parked() {
    unseen(|window, _, _| assert_parked(window));
}

#[test]
fn a_shown_host_has_a_title_bar_and_hands_the_keyboard_to_the_session() {
    unseen(|window, view, told| {
        unsafe { SendMessageW(window, WM_SHOW_HOST, Some(WPARAM(1)), None) };
        assert!(has(window, WS_CAPTION));
        let _ = unsafe { SetFocus(Some(window)) };
        assert_eq!(unsafe { GetFocus() }, view);
        assert_eq!(inner(view), inner(window));
        let area = work_area(unsafe { MonitorFromWindow(window, MONITOR_DEFAULTTOPRIMARY) });
        let rect = outer(window);
        assert!(rect.left >= area.left && rect.top >= area.top);
        assert!(rect.right <= area.left + area.width as i32 && rect.bottom <= area.top + area.height as i32);
        assert_eq!(told.try_iter().collect::<Vec<_>>(), [Event::Shown(true)]);
    });
}

#[test]
fn hiding_a_shown_host_parks_it_again() {
    unseen(|window, view, told| {
        unsafe { SendMessageW(window, WM_SHOW_HOST, Some(WPARAM(1)), None) };
        unsafe { SendMessageW(window, WM_SHOW_HOST, Some(WPARAM(0)), None) };
        assert_parked(window);
        assert_eq!(inner(view), (1280, 800));
        assert_eq!(told.try_iter().collect::<Vec<_>>(), [Event::Shown(true), Event::Shown(false)]);
    });
}

#[test]
fn the_close_button_of_the_window_puts_it_away_and_leaves_the_session_alone() {
    unseen(|window, _, told| {
        with_state(|state| state.machine.handle(Signal::Open));
        unsafe { SendMessageW(window, WM_SHOW_HOST, Some(WPARAM(1)), None) };
        unsafe { SendMessageW(window, WM_CLOSE, None, None) };
        unsafe { SendMessageW(window, WM_CLOSE, None, None) };
        assert_parked(window);
        assert_eq!(phase(), Phase::Prompting);
        assert_eq!(told.try_iter().collect::<Vec<_>>(), [Event::Shown(true), Event::Shown(false)]);
    });
}

#[test]
fn a_minimized_host_goes_back_to_its_parking_spot() {
    unseen(|window, _, told| {
        unsafe { SendMessageW(window, WM_SHOW_HOST, Some(WPARAM(1)), None) };
        let _ = unsafe { ShowWindow(window, SW_MINIMIZE) };
        drain();
        assert_parked(window);
        assert_eq!(told.try_iter().last(), Some(Event::Shown(false)));
    });
}

#[test]
fn closing_the_desk_takes_the_window_down() {
    unseen(|window, _, told| {
        with_state(|state| state.machine.handle(Signal::Open));
        unsafe { SendMessageW(window, WM_CLOSE_HOST, None, None) };
        assert!(!unsafe { IsWindow(Some(window)) }.as_bool());
        let gone = Event::Disconnected { reason: DisconnectReason::Closed, detail: None };
        assert_eq!(told.try_iter().collect::<Vec<_>>(), [gone]);
    });
}

/// Not on a desktop of its own, because the control refuses to connect there.
#[test]
fn closing_a_connecting_desk_ends_its_thread() {
    let (done, ended) = channel();
    thread::spawn(move || {
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.unwrap();
        let window = create_frame(SESSION, "KnightSight: Own desk").unwrap();
        let (view, control) = embed(window, SESSION).unwrap();
        let rdp: IDispatch = control.cast().unwrap();
        // An address nothing answers on keeps the control connecting.
        auto::put(&rdp, "Server", &"192.0.2.1".into()).unwrap();
        let advice = Some(advise(&control).unwrap());
        let (events, told) = channel();
        STATE.set(Some(State { window, owner: HWND::default(), view, shown: false, size: SESSION, machine: Machine::default(), events, control: Some(rdp.clone()), advice }));
        place(window, parked(SESSION), false);
        signal(Signal::Open);
        signal(Signal::Credentials);
        auto::call(&rdp, "Connect", &[]).unwrap();
        drop((rdp, control));
        unsafe { PostMessageW(Some(window), WM_CLOSE_HOST, WPARAM(0), LPARAM(0)) }.unwrap();
        pump(window);
        STATE.set(None);
        unsafe { CoUninitialize() };
        let _ = done.send(told.try_iter().last());
    });
    let last = ended.recv_timeout(Duration::from_secs(12)).expect("the thread goes on after its window is gone");
    assert!(matches!(last, Some(Event::Disconnected { reason: DisconnectReason::Closed, .. })));
}
