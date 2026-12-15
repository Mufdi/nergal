use url::Url;

use super::policy::{
    NavPolicy, PolicyError, allow_navigation, is_app_origin, label_for_tab, tab_for_label,
};

fn url(raw: &str) -> Url {
    Url::parse(raw).unwrap()
}

fn dev_url() -> Url {
    url("http://localhost:1420")
}

#[test]
fn subframe_documents_still_load() {
    for allowed in [
        "https://example.com",
        "http://localhost:5173",
        "about:blank",
        "about:srcdoc",
        "blob:https://example.com/x",
        "data:text/html,x",
    ] {
        assert!(
            allow_navigation(&url(allowed), Some(&dev_url()), true),
            "{allowed} must load"
        );
    }
    assert!(!allow_navigation(
        &url("file:///etc/hosts"),
        Some(&dev_url()),
        true
    ));
}

#[test]
fn page_initiated_navigation_to_a_blocked_scheme() {
    for blocked in [
        "file:///etc/hosts",
        "javascript:alert(1)",
        "chrome://gpu",
        "ftp://h",
    ] {
        assert!(
            !allow_navigation(&url(blocked), Some(&dev_url()), true),
            "{blocked} must be refused"
        );
    }
    assert!(allow_navigation(
        &url("https://example.com"),
        Some(&dev_url()),
        true
    ));
}

#[test]
fn child_cannot_navigate_to_the_app_origin() {
    let dev = dev_url();

    for app in [
        "http://localhost:1420/index.html",
        "tauri://localhost/",
        "http://tauri.localhost/",
    ] {
        assert!(is_app_origin(&url(app), Some(&dev), true), "{app}");
        assert!(!allow_navigation(&url(app), Some(&dev), true), "{app}");
    }
    assert!(!is_app_origin(
        &url("http://localhost:5173/"),
        Some(&dev),
        true
    ));
    assert!(allow_navigation(
        &url("http://localhost:5173/"),
        Some(&dev),
        true
    ));
}

#[test]
fn packaged_build_allows_port_1420() {
    let dev = dev_url();

    assert!(is_app_origin(&url("tauri://localhost/"), Some(&dev), false));
    assert!(is_app_origin(
        &url("http://tauri.localhost/"),
        Some(&dev),
        false
    ));
    assert!(!is_app_origin(
        &url("http://localhost:1420/"),
        Some(&dev),
        false
    ));
    assert!(allow_navigation(
        &url("http://localhost:1420/"),
        Some(&dev),
        false
    ));
    assert!(!allow_navigation(
        &url("tauri://localhost/"),
        Some(&dev),
        false
    ));
}

#[test]
fn navigation_policy_carries_the_mode_into_the_host() {
    let dev = NavPolicy::new(Some(dev_url()), true);
    let packaged = NavPolicy::new(Some(dev_url()), false);

    assert!(dev.allows(&url("https://example.com/")));
    assert!(!dev.allows(&url("file:///etc/hosts")));
    assert!(!dev.allows(&url("http://localhost:1420/")));
    assert!(packaged.allows(&url("http://localhost:1420/")));
}

#[test]
fn labels_are_built_from_safe_tab_ids_only() {
    assert_eq!(
        label_for_tab("bt-1734-ab").as_deref(),
        Ok("browser-bt-1734-ab")
    );
    assert_eq!(label_for_tab("a b"), Err(PolicyError::InvalidTabId));
    assert_eq!(
        tab_for_label("browser-bt-1734-ab").as_deref(),
        Some("bt-1734-ab")
    );
    assert_eq!(tab_for_label("main"), None);
}
