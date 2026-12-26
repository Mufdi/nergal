use super::{log_pr_signature_change, pr_signature_cache, release_session_caches};
use crate::hooks::events::GithubPr;

fn pr(number: u64) -> Option<GithubPr> {
    Some(GithubPr {
        number: Some(number),
        url: None,
        review_state: None,
        kind: None,
    })
}

fn cached(session: &str) -> Option<String> {
    pr_signature_cache().lock().unwrap().get(session).cloned()
}

#[test]
fn session_end_releases_the_cached_pr_signature() {
    // The cache is process-wide, so the ids are this test's own.
    log_pr_signature_change("release-S1", &pr(7));
    log_pr_signature_change("release-S2", &pr(9));
    assert_eq!(cached("release-S1").as_deref(), Some("pr:7"));

    release_session_caches("release-S1");

    assert_eq!(cached("release-S1"), None);
    assert_eq!(cached("release-S2").as_deref(), Some("pr:9"));
}
