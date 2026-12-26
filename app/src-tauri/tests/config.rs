use std::fs;
use std::path::Path;

use serde_json::Value;

// Tauri swaps in a platform file's windows array whole, so each one has to leave the panel to
// panel() in main.rs, which builds it once and fails on a second window labelled main.
#[test]
fn every_platform_leaves_the_panel_window_to_the_app() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if !(name.starts_with("tauri.") && name.ends_with(".conf.json")) {
            continue;
        }
        let config: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        let Some(windows) = config.pointer("/app/windows").and_then(Value::as_array) else { continue };
        for window in windows.iter().filter(|w| w["label"] == "main") {
            assert_eq!(window["create"], Value::Bool(false), "{name} lets Tauri create the panel window itself");
        }
    }
}
