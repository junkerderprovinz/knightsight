//! The own desk on Linux, on a screen of its own that needs no desktop around it: Xvfb,
//! dbus-run-session and, for the controls, Python's GTK 3 bindings have to be installed.
//! `cargo test -p knightsight-tisch --test linux -- --ignored`

#[cfg(target_os = "linux")]
mod cases;
#[cfg(target_os = "linux")]
mod window;

fn main() {
    #[cfg(target_os = "linux")]
    {
        let args: Vec<String> = std::env::args().skip(1).collect();
        match args.first().map(String::as_str) {
            Some("window") => window::run(&args[1..]),
            Some("--ignored") => cases::run(args.get(1).map(String::as_str)),
            _ => {}
        }
    }
}
