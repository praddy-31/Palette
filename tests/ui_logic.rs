//! Settings' JavaScript tests (`tests/ui/`: keys, Find a setting, the theme's look, the fallback
//! tokens; outside `app/ui` so they don't ship inside the app), run by `cargo test` so one command
//! checks everything. They need node; on a machine without it they are skipped with a note, not
//! failed (the app itself never needs node).

use std::path::Path;
use std::process::Command;

#[test]
fn settings_javascript_tests_pass() {
    if Command::new("node").arg("--version").output().is_err() {
        eprintln!("skipped: node isn't installed (tests/ui/ need it)");
        return;
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    // Named one by one: Node before 23 takes no folder here.
    let mut files: Vec<_> = std::fs::read_dir(root.join("tests/ui"))
        .expect("tests/ui")
        .map(|e| e.unwrap().path())
        .filter(|p| p.to_string_lossy().contains(".test."))
        .collect();
    files.sort();
    assert!(!files.is_empty(), "no tests in tests/ui");
    let out = Command::new("node")
        .arg("--test")
        .args(&files)
        .current_dir(root)
        .output()
        .expect("run node --test");
    assert!(
        out.status.success(),
        "node --test tests/ui/ failed:\n{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}
