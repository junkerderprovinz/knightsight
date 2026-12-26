use std::env;
use std::path::Path;

// app/scripts/desk-helper.mjs leaves the helper here before a release build, and the panel
// carries it inside its exe. A release built without it could not set up the own desk.
const DESK_HELPER: &str = "binaries/knightsight-desk-helper.exe";

fn main() {
    println!("cargo::rustc-check-cfg=cfg(desk_helper)");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let helper = Path::new(DESK_HELPER);
        if helper.is_file() {
            let path = helper.canonicalize().expect("the desk helper has a full path");
            println!("cargo::rerun-if-changed={DESK_HELPER}");
            println!("cargo::rustc-cfg=desk_helper");
            println!("cargo::rustc-env=KNIGHTSIGHT_DESK_HELPER={}", path.display());
        } else if env::var("PROFILE").as_deref() == Ok("release") {
            panic!("{DESK_HELPER} is missing. Build the release with `npm run tauri build` in app/, which builds the helper first.");
        }
    }
    tauri_build::build();
}
