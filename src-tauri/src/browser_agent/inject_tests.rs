use std::fs;
use std::path::Path;
use std::sync::Arc;

use super::fake_host::RecordingEmitter;
use super::hooks::BrowserAgentHooks;
use super::shared::BrowserAgentShared;
use crate::browser_webview::hooks::ChildHooks;
use crate::browser_webview::host::PageScript;

const CONSOLE_PLACEHOLDER: &str = "__NERGAL_CONSOLE_NAME__";
const RUNTIME_WORLD: &str = "nergal-agent";

fn hooks() -> (Arc<BrowserAgentShared>, BrowserAgentHooks) {
    let shared = Arc::new(BrowserAgentShared::new());
    let hooks = BrowserAgentHooks::new(shared.clone(), Arc::new(RecordingEmitter::default()));
    (shared, hooks)
}

fn split(scripts: Vec<PageScript>) -> (PageScript, PageScript) {
    assert_eq!(scripts.len(), 2, "{scripts:?}");
    let mut runtime = None;
    let mut console = None;
    for script in scripts {
        match script.world.as_deref() {
            Some(RUNTIME_WORLD) => runtime = Some(script),
            None => console = Some(script),
            other => panic!("unexpected world {other:?}"),
        }
    }
    (
        runtime.expect("a script for the isolated world"),
        console.expect("a script for the main world"),
    )
}

fn recorder_name(shared: &BrowserAgentShared, tab: &str, console: &PageScript) -> String {
    let name = shared
        .console_name(tab)
        .unwrap_or_else(|| panic!("no recorder name stored for {tab}"));
    assert!(
        console.source.contains(&name),
        "the recorder source carries its own name"
    );
    name
}

#[test]
fn the_hook_returns_the_runtime_and_the_console_recorder() {
    let (_, hooks) = hooks();

    let (runtime, console) = split(hooks.user_scripts("bt-1", "s1"));

    assert_eq!(runtime.source, include_str!("runtime.js"));
    assert_eq!(runtime.world.as_deref(), Some(RUNTIME_WORLD));
    assert_eq!(console.world, None);
}

#[test]
fn recorder_name_is_not_fixed() {
    let (shared, hooks) = hooks();

    let (_, first) = split(hooks.user_scripts("bt-1", "s1"));
    let (_, second) = split(hooks.user_scripts("bt-2", "s1"));

    let first_name = recorder_name(&shared, "bt-1", &first);
    let second_name = recorder_name(&shared, "bt-2", &second);
    assert_ne!(first_name, second_name);
    for name in [&first_name, &second_name] {
        assert_ne!(name, "__nergal");
        assert_eq!(name.len(), 16, "{name}");
        assert!(name.chars().all(|c| c.is_ascii_hexdigit()), "{name}");
    }
}

#[test]
fn a_recreated_tab_gets_a_new_recorder_name() {
    let (shared, hooks) = hooks();
    let (_, first) = split(hooks.user_scripts("bt-1", "s1"));
    let before = recorder_name(&shared, "bt-1", &first);

    let (_, again) = split(hooks.user_scripts("bt-1", "s1"));

    assert_ne!(recorder_name(&shared, "bt-1", &again), before);
}

#[test]
fn no_source_keeps_the_placeholder() {
    let (_, hooks) = hooks();

    let (runtime, console) = split(hooks.user_scripts("bt-1", "s1"));

    assert!(!runtime.source.contains(CONSOLE_PLACEHOLDER));
    assert!(!console.source.contains(CONSOLE_PLACEHOLDER));
    assert!(!console.source.contains("__nergal\""));
}

#[test]
fn closing_every_tab_forgets_the_recorder_names() {
    let (shared, hooks) = hooks();
    let (_, console) = split(hooks.user_scripts("bt-1", "s1"));
    recorder_name(&shared, "bt-1", &console);

    hooks.on_close_all();

    assert_eq!(shared.console_name("bt-1"), None);
}

fn assigns_a_window_property(source: &str) -> Option<String> {
    for (at, _) in source.match_indices("window.") {
        let rest = &source[at + "window.".len()..];
        let name_len = rest
            .find(|c: char| !(c.is_alphanumeric() || c == '_' || c == '$'))
            .unwrap_or(rest.len());
        let after = rest[name_len..].trim_start();
        if name_len > 0 && after.starts_with('=') && !after.starts_with("==") {
            return Some(rest[..name_len].to_string());
        }
    }
    None
}

#[test]
fn the_runtime_source_assigns_no_window_property() {
    assert_eq!(assigns_a_window_property(include_str!("runtime.js")), None);
}

#[test]
fn the_window_scan_tells_an_assignment_from_a_read_and_a_comparison() {
    assert_eq!(
        assigns_a_window_property("window.__x = 1"),
        Some("__x".into())
    );
    assert_eq!(assigns_a_window_property("if (window.a == b) {}"), None);
    assert_eq!(
        assigns_a_window_property("const w = window.innerWidth;"),
        None
    );
}

#[test]
fn browser_agent_production_sources_use_no_tauri_webview_api() {
    const FORBIDDEN: [&str; 4] = [
        "with_webview",
        "initialization_script",
        "on_page_load",
        "add_child",
    ];
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/browser_agent");
    let mut found = Vec::new();
    for entry in fs::read_dir(&dir).expect("browser_agent source directory") {
        let path = entry.expect("directory entry").path();
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        let production = name.ends_with(".rs")
            && !name.ends_with("_tests.rs")
            && !matches!(
                name,
                "fake_host.rs" | "recording_host.rs" | "drop_probe_host.rs"
            );
        if !production {
            continue;
        }
        let source = fs::read_to_string(&path).expect("readable source file");
        for word in FORBIDDEN {
            if source.contains(word) {
                found.push(format!("{name} uses {word}"));
            }
        }
    }
    assert!(
        found.is_empty(),
        "agent pages are raw WebKit views driven through user scripts: {found:?}"
    );
}
