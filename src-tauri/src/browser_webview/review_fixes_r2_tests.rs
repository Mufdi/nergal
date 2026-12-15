use std::path::Path;
use std::sync::mpsc;

use anyhow::anyhow;
use url::Url;

use super::context_cache::ProfileCache;
use super::crash_budget::crash_page_url;
use super::delivery::{Delivery, finish};
use super::edge_resize::{Edge, edge_at};
use super::fake_host::{DEV_URL, rig};
use super::policy::is_app_origin;
use super::registry::BrowserWebviewRegistry;
use super::registry_tests::live;

fn production_tauri_line() -> String {
    let manifest = include_str!("../../Cargo.toml");
    let mut in_dependencies = false;
    for line in manifest.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_dependencies = line == "[dependencies]";
            continue;
        }
        if in_dependencies && line.starts_with("tauri ") {
            return line.to_string();
        }
    }
    String::new()
}

#[test]
fn no_panic_on_press_unstable_stays_in_production_dependencies() {
    let line = production_tauri_line();

    assert!(
        line.contains("\"unstable\""),
        "tauri's own edge-resize handler panics on the overlay-wrapped host. Fix: keep the `unstable` feature on `tauri` in [dependencies], got: {line}"
    );
}

#[test]
fn drag_the_right_edge_hits_the_east_band() {
    assert_eq!(edge_at(1000, 700, 995.0, 300.0), Some(Edge::East));
    assert_eq!(edge_at(1000, 700, 992.0, 300.0), Some(Edge::East));
    assert_eq!(edge_at(1000, 700, 991.0, 300.0), None);
}

#[test]
fn every_edge_and_corner_resolves() {
    assert_eq!(edge_at(1000, 700, 3.0, 300.0), Some(Edge::West));
    assert_eq!(edge_at(1000, 700, 500.0, 2.0), Some(Edge::North));
    assert_eq!(edge_at(1000, 700, 500.0, 698.0), Some(Edge::South));
    assert_eq!(edge_at(1000, 700, 2.0, 2.0), Some(Edge::NorthWest));
    assert_eq!(edge_at(1000, 700, 998.0, 2.0), Some(Edge::NorthEast));
    assert_eq!(edge_at(1000, 700, 2.0, 698.0), Some(Edge::SouthWest));
    assert_eq!(edge_at(1000, 700, 998.0, 698.0), Some(Edge::SouthEast));
}

#[test]
fn the_interior_and_outside_points_hit_no_edge() {
    assert_eq!(edge_at(1000, 700, 500.0, 300.0), None);
    assert_eq!(edge_at(1000, 700, -1.0, 300.0), None);
    assert_eq!(edge_at(1000, 700, 1000.0, 300.0), None);
    assert_eq!(edge_at(10, 10, 1.0, 1.0), None);
}

#[test]
fn storage_does_not_leak_across_profiles() {
    let mut cache: ProfileCache<u32> = ProfileCache::new();
    let mut made = 0;
    let mut make = || {
        made += 1;
        Ok(made)
    };

    let a = cache
        .get_or_create(Path::new("/profiles/a"), &mut make)
        .unwrap();
    let b = cache
        .get_or_create(Path::new("/profiles/b"), &mut make)
        .unwrap();
    let a_again = cache
        .get_or_create(Path::new("/profiles/a"), &mut make)
        .unwrap();

    assert_ne!(a, b);
    assert_eq!(a, a_again);
}

#[test]
fn a_failed_context_is_not_cached() {
    let mut cache: ProfileCache<u32> = ProfileCache::new();

    assert!(
        cache
            .get_or_create(Path::new("/profiles/a"), || Err(anyhow!("no disk")))
            .is_err()
    );

    assert_eq!(
        cache
            .get_or_create(Path::new("/profiles/a"), || Ok(7))
            .unwrap(),
        7
    );
}

#[test]
fn a_late_create_is_undone_instead_of_kept() {
    let delivery = Delivery::new();
    let (tx, rx) = mpsc::channel();
    assert!(delivery.abandon());
    let mut undone = None;

    finish(&delivery, &tx, Ok("view"), |value| undone = Some(value));

    assert_eq!(undone, Some("view"));
    assert!(rx.try_recv().is_err());
}

#[test]
fn a_create_in_time_is_delivered_and_not_undone() {
    let delivery = Delivery::new();
    let (tx, rx) = mpsc::channel();
    let mut undone = false;

    finish(&delivery, &tx, Ok("view"), |_| undone = true);

    assert!(!undone);
    assert_eq!(rx.try_recv().unwrap().unwrap(), "view");
    assert!(!delivery.abandon());
}

#[test]
fn a_late_failure_has_nothing_to_undo() {
    let delivery = Delivery::new();
    let (tx, _rx) = mpsc::channel::<anyhow::Result<&str>>();
    assert!(delivery.abandon());
    let mut undone = false;

    finish(&delivery, &tx, Err(anyhow!("boom")), |_| undone = true);

    assert!(!undone);
    assert!(delivery.is_abandoned());
}

#[test]
fn only_the_generated_crash_page_is_not_adopted_as_the_page_url() {
    let registry = BrowserWebviewRegistry::new();
    live(&registry, "bt-1", "s1");
    assert!(registry.adopt_page_url("bt-1", "https://bank.test/"));

    assert!(registry.adopt_page_url("bt-1", "data:text/html,real-data-page"));
    assert!(!registry.adopt_page_url("bt-1", &crash_page_url()));

    assert_eq!(
        registry.current_url("bt-1").as_deref(),
        Some("data:text/html,real-data-page")
    );
}

#[test]
fn a_data_page_is_not_adopted_while_the_tab_is_crashed() {
    let registry = BrowserWebviewRegistry::new();
    live(&registry, "bt-1", "s1");
    assert!(registry.adopt_page_url("bt-1", "https://bank.test/"));
    let now = std::time::Instant::now();
    for _ in 0..4 {
        registry.record_crash("bt-1", now);
    }
    assert!(registry.is_crashed("bt-1"));

    assert!(!registry.adopt_page_url("bt-1", "data:text/html,whatever-the-engine-reports"));

    assert_eq!(
        registry.current_url("bt-1").as_deref(),
        Some("https://bank.test/")
    );
}

#[test]
fn open_tab_refuses_the_app_origin_like_navigate() {
    let rig = rig();

    for (index, target) in [
        "tauri://localhost/",
        "http://tauri.localhost/",
        DEV_URL,
        "http://127.0.0.1:1420/",
        "http://[::1]:1420/",
    ]
    .into_iter()
    .enumerate()
    {
        let tab = format!("bt-{index}");
        let outcome = rig.open_url("s1", &tab, target);
        assert!(outcome.is_err(), "{target} opened: {outcome:?}");
        assert!(!rig.registry.exists(&tab), "{target} left an entry");
    }
}

#[test]
fn the_dev_origin_matches_across_loopback_names_only_on_its_port() {
    let dev = Url::parse(DEV_URL).unwrap();

    for app in [
        "http://127.0.0.1:1420/",
        "http://[::1]:1420/x",
        "http://localhost:1420/",
    ] {
        assert!(
            is_app_origin(&Url::parse(app).unwrap(), Some(&dev), true),
            "{app}"
        );
    }
    for other in [
        "http://127.0.0.1:5173/",
        "http://example.com:1420/",
        "https://127.0.0.1:1420/",
    ] {
        assert!(
            !is_app_origin(&Url::parse(other).unwrap(), Some(&dev), true),
            "{other}"
        );
    }
}
