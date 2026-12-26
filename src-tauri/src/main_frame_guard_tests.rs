use super::frame_load_allowed;
use url::Url;

fn url(value: &str) -> Url {
    Url::parse(value).unwrap()
}

fn allowed(value: &str, is_main: bool, is_dev: bool) -> bool {
    let dev = url("http://localhost:1420/");
    frame_load_allowed(&url(value), is_main, Some(&dev), is_dev)
}

#[test]
fn loads_away_from_the_app_page_are_refused() {
    for target in [
        "https://example.com/",
        "http://localhost:3000/",
        "tauri://localhost/other.md",
        "tauri://other.host/",
        "file:///etc/hosts",
        "data:text/html,x",
        "about:config",
        "nergal://session/new",
    ] {
        assert!(!allowed(target, true, false), "{target}");
        assert!(!allowed(target, true, true), "{target}");
    }
    #[cfg(not(windows))]
    assert!(!allowed("http://tauri.localhost/", true, false));
}

#[test]
fn the_app_page_and_its_reload_are_allowed() {
    for target in [
        "tauri://localhost",
        "tauri://localhost/",
        "tauri://localhost/index.html",
        "tauri://localhost?nergal-reload=crash",
        "about:blank",
        "about:srcdoc",
        "blob:tauri://localhost/0b1c",
    ] {
        assert!(allowed(target, true, false), "{target}");
    }
}

#[test]
fn the_dev_server_page_is_allowed_only_in_a_dev_build() {
    for target in [
        "http://localhost:1420/",
        "http://localhost:1420/?nergal-reload=crash",
    ] {
        assert!(allowed(target, true, true), "{target}");
        assert!(!allowed(target, true, false), "{target}");
    }
    assert!(!allowed("http://localhost:1420/other.md", true, true));
}

#[test]
fn embedded_frames_keep_loading() {
    for target in [
        "https://example.com/",
        "http://localhost:3000/page",
        "about:srcdoc",
        "data:text/html,x",
    ] {
        assert!(allowed(target, false, false), "{target}");
    }
}
