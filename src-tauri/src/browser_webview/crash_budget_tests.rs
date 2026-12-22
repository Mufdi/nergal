use std::time::{Duration, Instant};

use url::Url;

use super::crash_budget::{CrashAction, CrashBudget, crash_page_url};
use super::policy::allow_navigation;

#[test]
fn crash_loop_is_bounded() {
    let start = Instant::now();
    let mut budget = CrashBudget::new();

    for crash in 0..3 {
        let now = start + Duration::from_secs(crash * 10);
        assert_eq!(budget.on_crash(now), CrashAction::Reload, "crash {crash}");
    }
    let fourth = budget.on_crash(start + Duration::from_secs(30));

    assert_eq!(fourth, CrashAction::CrashPage(crash_page_url()));
}

#[test]
fn crash_budget_resets_after_sixty_seconds() {
    let start = Instant::now();
    let mut budget = CrashBudget::new();
    for crash in 0..3 {
        budget.on_crash(start + Duration::from_secs(crash));
    }
    assert_eq!(
        budget.on_crash(start + Duration::from_secs(5)),
        CrashAction::CrashPage(crash_page_url())
    );

    let later = start + Duration::from_secs(5 + 61);

    assert_eq!(budget.on_crash(later), CrashAction::Reload);
}

#[test]
fn crash_page_url_passes_the_navigation_filter() {
    let page = Url::parse(&crash_page_url()).expect("the crash page is a valid URL");

    assert!(allow_navigation(&page, None, false));
    assert!(
        crash_page_url().contains("crashed repeatedly"),
        "the page must say it crashed"
    );
}
