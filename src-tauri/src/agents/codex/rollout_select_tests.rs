use super::*;
use crate::platform_proc::HeldFiles;
use std::collections::HashSet;
use std::path::PathBuf;

const T: u64 = 1_700_000_000; // 2023-11-14T22:13:20Z

const U1: &str = "0199a1b2-0000-7000-8000-000000000001";
const U2: &str = "0199a1b2-0000-7000-8000-000000000002";
const U3: &str = "0199a1b2-0000-7000-8000-000000000003";

const TS_BEFORE_HOUR: &str = "2023-11-14T21:13:20.000Z"; // T - 3600
const TS_MINUS_6: &str = "2023-11-14T22:13:14.000Z";
const TS_MINUS_5: &str = "2023-11-14T22:13:15.000Z";
const TS_PLUS_1: &str = "2023-11-14T22:13:21.000Z";
const TS_PLUS_2: &str = "2023-11-14T22:13:22.000Z";
const TS_PLUS_20: &str = "2023-11-14T22:13:40.000Z";
const TS_PLUS_30: &str = "2023-11-14T22:13:50.000Z";
const TS_PLUS_600: &str = "2023-11-14T22:23:20.000Z";

fn meta_line(id: &str, cwd: &str, ts: Option<&str>, parent: Option<&str>) -> String {
    let mut payload = serde_json::json!({ "id": id, "cwd": cwd });
    if let Some(ts) = ts {
        payload["timestamp"] = ts.into();
    }
    if let Some(parent) = parent {
        payload["parent_thread_id"] = parent.into();
    }
    serde_json::json!({ "timestamp": "x", "type": "session_meta", "payload": payload }).to_string()
}

fn rollout(name: &str, mtime: u64, line: String) -> (PathBuf, u64, String) {
    (PathBuf::from(format!("sessions/{name}.jsonl")), mtime, line)
}

fn fresh() -> RolloutTarget {
    RolloutTarget::Fresh {
        cwd: PathBuf::from("/w"),
        spawned_at: T,
    }
}

fn modified() -> RolloutTarget {
    RolloutTarget::Modified {
        cwd: PathBuf::from("/w"),
        spawned_at: T,
    }
}

fn by_id(id: &str) -> RolloutTarget {
    RolloutTarget::ById {
        thread_id: id.to_string(),
    }
}

fn nobody() -> HashSet<String> {
    HashSet::new()
}

fn picked_id(
    candidates: &[(PathBuf, u64, String)],
    target: &RolloutTarget,
    held: &HeldFiles,
) -> Option<String> {
    select_rollout(candidates, target, &nobody(), held).map(|(_, meta)| meta.id)
}

fn held(names: &[&str]) -> HeldFiles {
    HeldFiles::Held(
        names
            .iter()
            .map(|n| PathBuf::from(format!("sessions/{n}.jsonl")))
            .collect(),
    )
}

#[test]
fn a_utc_timestamp_with_milliseconds_parses_to_epoch_seconds() {
    assert_eq!(
        parse_utc_timestamp_secs("2026-12-01T10:00:01.123Z"),
        Some(1_796_119_201)
    );
}

#[test]
fn a_leap_day_counts_and_the_day_after_follows() {
    assert_eq!(
        parse_utc_timestamp_secs("2024-02-29T00:00:00Z"),
        Some(1_709_164_800)
    );
    assert_eq!(
        parse_utc_timestamp_secs("2024-03-01T00:00:00.000Z"),
        Some(1_709_251_200)
    );
}

#[test]
fn a_malformed_timestamp_is_none() {
    for bad in [
        "",
        "yesterday",
        "2026-12-01",
        "2026-13-01T00:00:00.000Z",
        "2026-12-01T10:00:01.123",
    ] {
        assert_eq!(parse_utc_timestamp_secs(bad), None, "{bad:?}");
    }
}

#[test]
fn a_session_meta_line_without_a_parent_is_a_root_thread() {
    let info = parse_session_meta(&meta_line(U1, "/w", Some(TS_PLUS_1), None)).unwrap();

    assert_eq!(info.id, U1);
    assert_eq!(info.cwd, "/w");
    assert_eq!(info.created_at_secs, Some(T + 1));
    assert!(info.is_root);
}

#[test]
fn a_session_meta_line_with_a_parent_thread_is_not_a_root() {
    let info = parse_session_meta(&meta_line(U1, "/w", Some(TS_PLUS_1), Some(U2))).unwrap();

    assert!(!info.is_root);
}

#[test]
fn a_session_meta_line_without_a_timestamp_has_no_creation_time() {
    let info = parse_session_meta(&meta_line(U1, "/w", None, None)).unwrap();

    assert_eq!(info.created_at_secs, None);
}

#[test]
fn a_first_line_that_is_not_a_session_meta_is_none() {
    assert!(parse_session_meta(r#"{"type":"turn_context","payload":{"model":"m"}}"#).is_none());
    assert!(parse_session_meta("garbage").is_none());
    assert!(parse_session_meta("").is_none());
}

#[test]
fn read_first_line_returns_only_the_first_line() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("rollout-a.jsonl");
    std::fs::write(&path, "first\nsecond\nthird\n").unwrap();

    assert_eq!(read_first_line(&path).as_deref(), Some("first"));
}

#[test]
fn read_first_line_is_none_for_an_empty_or_missing_file() {
    let dir = tempfile::tempdir().unwrap();
    let empty = dir.path().join("rollout-empty.jsonl");
    std::fs::write(&empty, "").unwrap();

    assert_eq!(read_first_line(&empty), None);
    assert_eq!(read_first_line(&dir.path().join("missing.jsonl")), None);
}

#[test]
fn a_rollout_written_after_the_spawn_with_a_matching_cwd_is_bound() {
    let c = [rollout(
        "a",
        T + 90,
        meta_line(U1, "/w", Some(TS_PLUS_1), None),
    )];

    assert_eq!(
        picked_id(&c, &fresh(), &HeldFiles::Unsupported).as_deref(),
        Some(U1)
    );
    assert_eq!(picked_id(&c, &fresh(), &held(&["a"])).as_deref(), Some(U1));
}

#[test]
fn an_older_conversation_in_the_same_cwd_is_not_bound() {
    let c = [rollout(
        "old",
        T + 10,
        meta_line(U1, "/w", Some(TS_BEFORE_HOUR), None),
    )];

    assert_eq!(picked_id(&c, &fresh(), &HeldFiles::Unsupported), None);
    assert_eq!(picked_id(&c, &fresh(), &held(&["old"])), None);
}

#[test]
fn the_spawn_timestamp_window_opens_five_seconds_before_the_spawn() {
    let at_edge = [rollout("a", T, meta_line(U1, "/w", Some(TS_MINUS_5), None))];
    let past_edge = [rollout("a", T, meta_line(U1, "/w", Some(TS_MINUS_6), None))];

    assert_eq!(
        picked_id(&at_edge, &fresh(), &HeldFiles::Unsupported).as_deref(),
        Some(U1)
    );
    assert_eq!(
        picked_id(&past_edge, &fresh(), &HeldFiles::Unsupported),
        None
    );
}

#[test]
fn a_subagent_rollout_is_not_bound() {
    let c = [rollout(
        "sub",
        T + 20,
        meta_line(U2, "/w", Some(TS_PLUS_20), Some(U1)),
    )];

    assert_eq!(picked_id(&c, &fresh(), &HeldFiles::Unsupported), None);
}

#[test]
fn a_root_rollout_wins_over_a_subagent_one_in_the_same_launch() {
    let c = [
        rollout(
            "sub",
            T + 20,
            meta_line(U2, "/w", Some(TS_PLUS_1), Some(U1)),
        ),
        rollout("root", T + 20, meta_line(U1, "/w", Some(TS_PLUS_20), None)),
    ];

    assert_eq!(
        picked_id(&c, &fresh(), &HeldFiles::Unsupported).as_deref(),
        Some(U1)
    );
}

#[test]
fn a_rollout_of_another_cwd_is_not_bound() {
    let c = [rollout(
        "other",
        T + 20,
        meta_line(U1, "/elsewhere", Some(TS_PLUS_1), None),
    )];

    assert_eq!(picked_id(&c, &fresh(), &HeldFiles::Unsupported), None);
}

#[test]
fn a_rollout_without_a_creation_time_is_not_bound() {
    let c = [rollout("a", T + 20, meta_line(U1, "/w", None, None))];

    assert_eq!(picked_id(&c, &fresh(), &HeldFiles::Unsupported), None);
}

#[test]
fn a_codex_started_outside_the_session_is_not_bound_when_the_process_tree_does_not_hold_it() {
    let c = [rollout(
        "foreign",
        T + 600,
        meta_line(U2, "/w", Some(TS_PLUS_600), None),
    )];

    assert_eq!(picked_id(&c, &fresh(), &held(&["something-else"])), None);
    assert_eq!(picked_id(&c, &fresh(), &held(&[])), None);
    assert_eq!(
        picked_id(&c, &fresh(), &held(&["foreign"])).as_deref(),
        Some(U2)
    );
}

#[test]
fn among_several_held_fresh_candidates_only_the_held_one_counts() {
    let c = [
        rollout(
            "foreign",
            T + 600,
            meta_line(U2, "/w", Some(TS_PLUS_1), None),
        ),
        rollout("mine", T + 600, meta_line(U1, "/w", Some(TS_PLUS_20), None)),
    ];

    assert_eq!(
        picked_id(&c, &fresh(), &held(&["mine"])).as_deref(),
        Some(U1)
    );
}

#[test]
fn unreadable_open_files_select_nothing_for_a_fresh_launch() {
    let c = [rollout(
        "a",
        T + 20,
        meta_line(U1, "/w", Some(TS_PLUS_1), None),
    )];

    assert_eq!(picked_id(&c, &fresh(), &HeldFiles::Unavailable), None);
}

#[test]
fn without_open_file_support_the_closest_timestamp_to_the_spawn_wins() {
    let c = [
        rollout("far", T + 40, meta_line(U1, "/w", Some(TS_PLUS_30), None)),
        rollout("near", T + 40, meta_line(U2, "/w", Some(TS_PLUS_2), None)),
        rollout("mid", T + 40, meta_line(U3, "/w", Some(TS_PLUS_20), None)),
    ];

    assert_eq!(
        picked_id(&c, &fresh(), &HeldFiles::Unsupported).as_deref(),
        Some(U2)
    );
}

#[test]
fn a_thread_id_taken_by_another_session_is_skipped() {
    let c = [
        rollout("taken", T + 40, meta_line(U1, "/w", Some(TS_PLUS_1), None)),
        rollout("free", T + 40, meta_line(U2, "/w", Some(TS_PLUS_20), None)),
    ];
    let taken: HashSet<String> = [U1.to_string()].into_iter().collect();

    let picked = select_rollout(&c, &fresh(), &taken, &HeldFiles::Unsupported).map(|(_, m)| m.id);
    assert_eq!(picked.as_deref(), Some(U2));

    let only_taken = [c[0].clone()];
    assert!(select_rollout(&only_taken, &fresh(), &taken, &HeldFiles::Unsupported).is_none());
}

#[test]
fn a_resume_by_id_picks_that_thread_over_a_newer_rollout_of_the_same_cwd() {
    let c = [
        rollout(
            &format!("rollout-2026-12-01T10-00-00-{U2}"),
            T + 500,
            meta_line(U2, "/w", Some(TS_PLUS_1), None),
        ),
        rollout(
            &format!("rollout-2026-11-20T10-00-00-{U1}"),
            T - 86_400,
            meta_line(U1, "/w", Some(TS_BEFORE_HOUR), None),
        ),
    ];

    for h in [HeldFiles::Unsupported, HeldFiles::Unavailable, held(&[])] {
        assert_eq!(picked_id(&c, &by_id(U1), &h).as_deref(), Some(U1), "{h:?}");
    }
}

#[test]
fn a_resume_by_id_does_not_use_the_cwd() {
    let c = [rollout(
        &format!("rollout-2026-11-20T10-00-00-{U1}"),
        T - 86_400,
        meta_line(U1, "/moved-elsewhere", Some(TS_BEFORE_HOUR), None),
    )];

    assert_eq!(
        picked_id(&c, &by_id(U1), &HeldFiles::Unsupported).as_deref(),
        Some(U1)
    );
}

#[test]
fn a_file_named_after_the_thread_but_with_another_session_meta_id_is_not_selected() {
    let c = [rollout(
        &format!("rollout-2026-11-20T10-00-00-{U1}"),
        T,
        meta_line(U2, "/w", Some(TS_PLUS_1), None),
    )];

    assert_eq!(picked_id(&c, &by_id(U1), &HeldFiles::Unsupported), None);
}

#[test]
fn a_resume_by_id_with_no_such_rollout_selects_nothing() {
    let c = [rollout(
        &format!("rollout-2026-12-01T10-00-00-{U2}"),
        T + 500,
        meta_line(U2, "/w", Some(TS_PLUS_1), None),
    )];

    assert_eq!(picked_id(&c, &by_id(U1), &HeldFiles::Unsupported), None);
}

#[test]
fn a_continued_session_binds_the_rollout_it_appends_to() {
    let c = [
        rollout("v", T + 30, meta_line(U1, "/w", Some(TS_BEFORE_HOUR), None)),
        rollout("w", T - 60, meta_line(U2, "/w", Some(TS_BEFORE_HOUR), None)),
    ];

    assert_eq!(
        picked_id(&c, &modified(), &held(&["v", "w"])).as_deref(),
        Some(U1)
    );
    assert_eq!(
        picked_id(&c, &modified(), &HeldFiles::Unsupported).as_deref(),
        Some(U1)
    );
}

#[test]
fn a_continued_session_skips_a_newer_rollout_the_process_tree_does_not_hold() {
    let c = [
        rollout(
            "foreign",
            T + 50,
            meta_line(U2, "/w", Some(TS_BEFORE_HOUR), None),
        ),
        rollout(
            "mine",
            T + 30,
            meta_line(U1, "/w", Some(TS_BEFORE_HOUR), None),
        ),
    ];

    assert_eq!(
        picked_id(&c, &modified(), &held(&["mine"])).as_deref(),
        Some(U1)
    );
}

#[test]
fn a_continued_session_ignores_rollouts_not_modified_after_the_spawn() {
    let c = [rollout(
        "w",
        T - 60,
        meta_line(U2, "/w", Some(TS_BEFORE_HOUR), None),
    )];

    assert_eq!(picked_id(&c, &modified(), &held(&["w"])), None);
}

#[test]
fn a_continued_session_ignores_subagent_and_foreign_cwd_rollouts() {
    let c = [
        rollout(
            "sub",
            T + 50,
            meta_line(U2, "/w", Some(TS_BEFORE_HOUR), Some(U1)),
        ),
        rollout(
            "elsewhere",
            T + 50,
            meta_line(U3, "/x", Some(TS_BEFORE_HOUR), None),
        ),
    ];

    assert_eq!(picked_id(&c, &modified(), &HeldFiles::Unsupported), None);
}

#[test]
fn unreadable_open_files_select_nothing_for_a_continued_session() {
    let c = [rollout(
        "v",
        T + 30,
        meta_line(U1, "/w", Some(TS_BEFORE_HOUR), None),
    )];

    assert_eq!(picked_id(&c, &modified(), &HeldFiles::Unavailable), None);
}
