//! The own desk on a Mac, next to a program the person works in. The process that runs it needs
//! Screen Recording and Accessibility, and Firefox has to be installed.
//! `cargo test -p knightsight-tisch --test macos -- --ignored`

#[cfg(target_os = "macos")]
mod cases;

fn main() {
    #[cfg(target_os = "macos")]
    {
        let args: Vec<String> = std::env::args().skip(1).collect();
        if args.first().is_some_and(|arg| arg == "--ignored") {
            cases::run(args.get(1).cloned());
        }
    }
}
