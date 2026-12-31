// The helper starts from a logon task, where a console window would pop up in the session.
#![windows_subsystem = "windows"]

#[cfg(windows)]
fn main() -> std::process::ExitCode {
    knightsight_tisch::helper::main(std::env::args().skip(1))
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn main() -> std::process::ExitCode {
    knightsight_tisch::inside()
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
fn main() {}
