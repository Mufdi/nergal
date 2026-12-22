use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};

const INSTALLED: Option<&str> = Some("codex-cli 0.179.0");

async fn find(
    installed: Option<&str>,
    config: Option<&str>,
    answer: Result<&'static str, &'static str>,
) -> (Option<String>, usize) {
    let calls = AtomicUsize::new(0);
    let found = find_codex_update(installed, config, || {
        calls.fetch_add(1, Ordering::SeqCst);
        async move { answer.map(str::to_string).map_err(str::to_string) }
    })
    .await;
    (found, calls.load(Ordering::SeqCst))
}

#[test]
fn versions_compare_as_numbers() {
    let cases = [
        ("codex-cli 0.99.0", "rust-v0.100.0", "0.100.0"),
        ("codex-cli 0.179.9", "rust-v0.179.10", "0.179.10"),
        ("codex-cli 0.999.0", "rust-v1.0.0", "1.0.0"),
    ];
    for (installed, tag, newer) in cases {
        assert_eq!(
            newer_codex_release(installed, tag).as_deref(),
            Some(newer),
            "{installed} {tag}"
        );
    }
}

#[test]
fn an_equal_or_older_release_stays_silent() {
    let cases = [
        ("codex-cli 0.179.0", "rust-v0.179.0"),
        ("codex-cli 0.179.0", "rust-v0.178.9"),
        ("codex-cli 0.100.0", "rust-v0.99.0"),
    ];
    for (installed, tag) in cases {
        assert_eq!(
            newer_codex_release(installed, tag),
            None,
            "{installed} {tag}"
        );
    }
}

#[test]
fn an_unreadable_version_stays_silent() {
    let cases = [
        ("codex-cli 0.179.0", "nightly"),
        ("codex-cli 0.179.0", "rust-v0.180.0-alpha.1"),
        ("codex-cli 0.179.0", "rust-v1.x.0"),
        ("codex-cli 0.179.0", "v0.180.0"),
        ("codex-cli dev", "rust-v0.180.0"),
    ];
    for (installed, tag) in cases {
        assert_eq!(
            newer_codex_release(installed, tag),
            None,
            "{installed} {tag}"
        );
    }
}

#[tokio::test]
async fn a_newer_codex_release_shows_a_toast() {
    let (found, calls) = find(INSTALLED, None, Ok("rust-v0.180.0")).await;

    assert_eq!((found.as_deref(), calls), (Some("0.180.0"), 1));
}

#[tokio::test]
async fn a_failed_release_lookup_stays_silent() {
    let (found, calls) = find(INSTALLED, None, Err("offline")).await;

    assert_eq!((found, calls), (None, 1));
}

#[tokio::test]
async fn a_user_who_turned_the_check_off_gets_no_request() {
    let off = Some("check_for_update_on_startup = false\n");
    let on = Some("check_for_update_on_startup = true\n");
    let cases = [
        ("turned off", INSTALLED, off, 0),
        ("codex not installed", None, None, 0),
        ("turned on", INSTALLED, on, 1),
    ];
    for (name, installed, config, requests) in cases {
        let (_, calls) = find(installed, config, Ok("rust-v0.180.0")).await;

        assert_eq!(calls, requests, "{name}");
    }
}
