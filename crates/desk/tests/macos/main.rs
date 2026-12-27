//! The Mac desk against a real window: the target program the 1.x end-to-end test drives, which
//! writes every click and key it gets into a log. The cases share the screen, the pointer and
//! the focus, so they run one after another, and the process that runs them needs Screen
//! Recording and Accessibility. A plain test run has no desktop to use, so they run only when
//! asked for: `cargo test -p knightsight-desk --test macos -- --ignored`

#[cfg(target_os = "macos")]
mod cases;

fn main() {
    #[cfg(target_os = "macos")]
    if std::env::args().any(|arg| arg == "--ignored") {
        cases::run();
    }
}
