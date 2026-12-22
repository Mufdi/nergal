use std::fs;
use std::path::Path;

const FORBIDDEN: [&str; 3] = ["add_child", "WebviewBuilder", "WebviewWindowBuilder"];

fn is_production_source(name: &str) -> bool {
    name.ends_with(".rs") && !name.ends_with("_tests.rs") && name != "fake_host.rs"
}

fn offences(dir: &Path) -> Vec<String> {
    let mut found = Vec::new();
    for entry in fs::read_dir(dir).expect("browser_webview source directory") {
        let path = entry.expect("directory entry").path();
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        if !is_production_source(name) {
            continue;
        }
        let source = fs::read_to_string(&path).expect("readable source file");
        for word in FORBIDDEN {
            if source.contains(word) {
                found.push(format!("{name} uses {word}"));
            }
        }
    }
    found
}

#[test]
fn a_page_gets_no_tauri_ipc() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/browser_webview");

    let found = offences(&dir);

    assert!(
        found.is_empty(),
        "browser pages must be raw WebKit views, never tauri webviews (tauri injects its IPC into them): {found:?}"
    );
}

#[test]
fn browser_sources_never_use_a_tauri_webview_builder() {
    let dir = std::env::temp_dir().join(format!("nergal-no-builder-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    for (name, word) in [
        ("a.rs", "add_child"),
        ("b.rs", "WebviewBuilder"),
        ("c.rs", "WebviewWindowBuilder"),
    ] {
        fs::write(dir.join(name), format!("fn f() {{ {word}(); }}")).unwrap();
    }
    fs::write(dir.join("clean_tests.rs"), "fn f() { add_child(); }").unwrap();

    let flagged = offences(&dir);
    fs::remove_dir_all(&dir).unwrap();

    assert_eq!(flagged.len(), 3, "{flagged:?}");
    let sources = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/browser_webview");
    assert!(offences(&sources).is_empty());
}

#[test]
fn evaluate_cannot_call_nergal() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/browser_webview");

    let found = offences(&dir);

    assert!(
        found.is_empty(),
        "browser pages must be raw WebKit views, never tauri webviews (tauri injects its IPC into them): {found:?}"
    );
}

#[test]
fn the_scan_ignores_tests_and_the_fake_host() {
    assert!(is_production_source("layout_linux.rs"));
    assert!(!is_production_source("no_tauri_ipc_tests.rs"));
    assert!(!is_production_source("fake_host.rs"));
    assert!(!is_production_source("notes.md"));
}
