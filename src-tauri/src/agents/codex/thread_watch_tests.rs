use super::thread_watch::{ThreadState, classify, evaluate, last_turn_cwd, working_thread};
use crate::platform_proc::HeldFiles;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::time::{Duration, UNIX_EPOCH};

const WORKTREE: &str = "/repo/.worktrees/nergal/s1";
const FOREIGN: &str = "/data/codex-worktrees/ab12/repo";

fn meta_line(id: &str, cwd: &str, parent: Option<&str>) -> String {
    let parent = parent.map_or_else(String::new, |p| format!(r#","parent_thread_id":"{p}""#));
    format!(
        r#"{{"type":"session_meta","payload":{{"id":"{id}","cwd":"{cwd}","timestamp":"2026-12-01T10:00:00Z"{parent}}}}}"#
    )
}

fn meta_line_with(id: &str, cwd: &str, extra: serde_json::Value) -> String {
    let mut payload = serde_json::json!({
        "id": id,
        "cwd": cwd,
        "timestamp": "2026-12-01T10:00:00Z",
    });
    for (k, v) in extra.as_object().unwrap() {
        payload[k] = v.clone();
    }
    serde_json::json!({ "type": "session_meta", "payload": payload }).to_string()
}

fn turn_line(cwd: &str) -> String {
    format!(r#"{{"type":"turn_context","payload":{{"cwd":"{cwd}"}}}}"#)
}

fn filler_line(bytes: usize) -> String {
    format!(
        r#"{{"type":"response_item","payload":{{"text":"{}"}}}}"#,
        "x".repeat(bytes)
    )
}

fn rollout(dir: &Path, name: &str, lines: &[String], mtime_secs: u64) -> PathBuf {
    let path = dir.join(format!("rollout-{name}.jsonl"));
    std::fs::write(&path, lines.join("\n") + "\n").unwrap();
    File::options()
        .write(true)
        .open(&path)
        .unwrap()
        .set_modified(UNIX_EPOCH + Duration::from_secs(mtime_secs))
        .unwrap();
    path
}

fn check(
    bound: Option<&str>,
    working: Option<(&str, &str)>,
    dir: &str,
) -> super::thread_watch::ThreadCheck {
    let working_path = working.map(|(id, cwd)| (id, PathBuf::from(cwd)));
    classify(
        bound,
        working_path.as_ref().map(|(id, p)| (*id, p.as_path())),
        Path::new(dir),
    )
}

#[test]
fn the_newest_root_rollout_is_the_working_thread() {
    let dir = tempfile::tempdir().unwrap();
    let a = rollout(
        dir.path(),
        "a",
        &[meta_line("thread-a", WORKTREE, None)],
        100,
    );
    let b = rollout(
        dir.path(),
        "b",
        &[meta_line("thread-b", WORKTREE, None)],
        200,
    );

    let (id, _) = working_thread(&[a, b]).unwrap();

    assert_eq!(id, "thread-b");
}

#[test]
fn a_newer_subagent_rollout_is_not_the_working_thread() {
    let dir = tempfile::tempdir().unwrap();
    let root = rollout(
        dir.path(),
        "root",
        &[meta_line("thread-a", WORKTREE, None)],
        100,
    );
    let sub = rollout(
        dir.path(),
        "sub",
        &[meta_line("thread-sub", WORKTREE, Some("thread-a"))],
        200,
    );

    let (id, _) = working_thread(&[root, sub]).unwrap();

    assert_eq!(id, "thread-a");
}

#[test]
fn a_newer_review_rollout_without_a_parent_id_is_not_the_working_thread() {
    let dir = tempfile::tempdir().unwrap();
    let root = rollout(
        dir.path(),
        "root",
        &[meta_line_with(
            "thread-a",
            WORKTREE,
            serde_json::json!({ "source": "cli" }),
        )],
        100,
    );
    let review = rollout(
        dir.path(),
        "review",
        &[meta_line_with(
            "thread-review",
            WORKTREE,
            serde_json::json!({ "source": { "subagent": "review" } }),
        )],
        200,
    );

    let (id, _) = working_thread(&[root.clone(), review.clone()]).unwrap();
    let check = evaluate(
        &HeldFiles::Held(vec![root, review]),
        Some("thread-a"),
        Path::new(WORKTREE),
    )
    .unwrap();

    assert_eq!(id, "thread-a");
    assert_eq!(check.state, ThreadState::Ok);
}

#[test]
fn a_newer_guardian_review_rollout_is_not_the_working_thread() {
    let dir = tempfile::tempdir().unwrap();
    let root = rollout(
        dir.path(),
        "root",
        &[meta_line_with(
            "thread-a",
            WORKTREE,
            serde_json::json!({ "source": "cli", "thread_source": "user" }),
        )],
        100,
    );
    let guardian = rollout(
        dir.path(),
        "guardian",
        &[meta_line_with(
            "thread-guardian",
            WORKTREE,
            serde_json::json!({ "source": "cli", "thread_source": "guardian_review" }),
        )],
        200,
    );

    let (id, _) = working_thread(&[root, guardian]).unwrap();

    assert_eq!(id, "thread-a");
}

#[test]
fn no_held_root_rollout_means_no_working_thread() {
    let dir = tempfile::tempdir().unwrap();
    let sub = rollout(
        dir.path(),
        "sub",
        &[meta_line("thread-sub", WORKTREE, Some("thread-a"))],
        200,
    );
    let other = dir.path().join("notes.txt");
    std::fs::write(&other, "x").unwrap();

    assert!(working_thread(&[]).is_none());
    assert!(working_thread(&[sub, other, dir.path().join("rollout-gone.jsonl")]).is_none());
}

#[test]
fn the_working_directory_is_the_last_turn_context_cwd() {
    let dir = tempfile::tempdir().unwrap();
    let path = rollout(
        dir.path(),
        "t",
        &[
            meta_line("thread-a", WORKTREE, None),
            turn_line("/first/turn"),
            turn_line(FOREIGN),
        ],
        100,
    );

    assert_eq!(last_turn_cwd(&path), Some(PathBuf::from(FOREIGN)));
    let (_, cwd) = working_thread(&[path]).unwrap();
    assert_eq!(cwd, PathBuf::from(FOREIGN));
}

#[test]
fn without_a_turn_context_the_session_meta_cwd_is_the_fallback() {
    let dir = tempfile::tempdir().unwrap();
    let path = rollout(
        dir.path(),
        "t",
        &[meta_line("thread-a", WORKTREE, None)],
        100,
    );

    assert_eq!(last_turn_cwd(&path), Some(PathBuf::from(WORKTREE)));
}

#[test]
fn a_turn_context_behind_more_than_one_chunk_of_records_is_still_found() {
    let dir = tempfile::tempdir().unwrap();
    let mut lines = vec![meta_line("thread-a", WORKTREE, None), turn_line(FOREIGN)];
    lines.extend((0..40).map(|_| filler_line(8 * 1024)));
    let path = rollout(dir.path(), "t", &lines, 100);

    assert_eq!(last_turn_cwd(&path), Some(PathBuf::from(FOREIGN)));
}

#[test]
fn a_single_record_larger_than_one_chunk_does_not_hide_the_turn_context() {
    let dir = tempfile::tempdir().unwrap();
    let lines = vec![
        meta_line("thread-a", WORKTREE, None),
        turn_line(FOREIGN),
        filler_line(600 * 1024),
    ];
    let path = rollout(dir.path(), "t", &lines, 100);

    assert_eq!(last_turn_cwd(&path), Some(PathBuf::from(FOREIGN)));
}

#[test]
fn a_turn_in_another_thread_is_other_thread() {
    let got = check(Some("thread-1"), Some(("thread-2", WORKTREE)), WORKTREE);

    assert_eq!(got.state, ThreadState::OtherThread);
}

#[test]
fn a_cwd_outside_the_worktree_is_outside_worktree_and_names_the_cwd() {
    let got = check(Some("thread-1"), Some(("thread-1", FOREIGN)), WORKTREE);

    assert_eq!(got.state, ThreadState::OutsideWorktree);
    assert_eq!(got.cwd, Some(PathBuf::from(FOREIGN)));
}

#[test]
fn a_sibling_directory_sharing_the_name_prefix_is_outside() {
    let sibling = format!("{WORKTREE}0");

    let got = check(Some("thread-1"), Some(("thread-1", &sibling)), WORKTREE);

    assert_eq!(got.state, ThreadState::OutsideWorktree);
}

#[test]
fn a_subdirectory_of_the_worktree_is_ok() {
    let sub = format!("{WORKTREE}/app");

    let got = check(Some("thread-1"), Some(("thread-1", &sub)), WORKTREE);

    assert_eq!(got.state, ThreadState::Ok);
}

#[test]
fn the_own_thread_inside_the_worktree_is_ok() {
    let got = check(Some("thread-1"), Some(("thread-1", WORKTREE)), WORKTREE);

    assert_eq!(got.state, ThreadState::Ok);
}

#[test]
fn no_working_thread_is_ok() {
    assert_eq!(
        check(Some("thread-1"), None, WORKTREE).state,
        ThreadState::Ok
    );
}

#[test]
fn no_stored_thread_id_is_ok_even_for_a_foreign_cwd() {
    let got = check(None, Some(("thread-2", FOREIGN)), WORKTREE);

    assert_eq!(got.state, ThreadState::Ok);
}

#[cfg(unix)]
#[test]
fn a_worktree_reached_through_a_symlink_is_not_outside() {
    let dir = tempfile::tempdir().unwrap();
    let real = dir.path().join("real");
    std::fs::create_dir_all(real.join("app")).unwrap();
    let link = dir.path().join("link");
    std::os::unix::fs::symlink(&real, &link).unwrap();
    let real_cwd = real.join("app");

    let via_real = classify(Some("t1"), Some(("t1", real_cwd.as_path())), link.as_path());
    let via_link = classify(
        Some("t1"),
        Some(("t1", link.join("app").as_path())),
        real.as_path(),
    );

    assert_eq!(via_real.state, ThreadState::Ok);
    assert_eq!(via_link.state, ThreadState::Ok);
}

#[test]
fn state_names_match_the_event_payload() {
    assert_eq!(ThreadState::Ok.as_str(), "ok");
    assert_eq!(ThreadState::OtherThread.as_str(), "other_thread");
    assert_eq!(ThreadState::OutsideWorktree.as_str(), "outside_worktree");
}

#[test]
fn evaluate_reports_other_thread_from_the_held_rollouts() {
    let dir = tempfile::tempdir().unwrap();
    let own = rollout(
        dir.path(),
        "own",
        &[meta_line("thread-1", WORKTREE, None)],
        100,
    );
    let other = rollout(
        dir.path(),
        "other",
        &[meta_line("thread-2", WORKTREE, None)],
        200,
    );

    let got = evaluate(
        &HeldFiles::Held(vec![own, other]),
        Some("thread-1"),
        Path::new(WORKTREE),
    )
    .unwrap();

    assert_eq!(got.state, ThreadState::OtherThread);
}

#[test]
fn evaluate_returns_to_ok_when_the_own_thread_writes_last() {
    let dir = tempfile::tempdir().unwrap();
    let own = rollout(
        dir.path(),
        "own",
        &[meta_line("thread-1", WORKTREE, None), turn_line(WORKTREE)],
        300,
    );
    let other = rollout(
        dir.path(),
        "other",
        &[meta_line("thread-2", FOREIGN, None)],
        200,
    );

    let got = evaluate(
        &HeldFiles::Held(vec![own, other]),
        Some("thread-1"),
        Path::new(WORKTREE),
    )
    .unwrap();

    assert_eq!(got.state, ThreadState::Ok);
}

#[test]
fn evaluate_with_nothing_held_is_ok() {
    let got = evaluate(
        &HeldFiles::Held(vec![]),
        Some("thread-1"),
        Path::new(WORKTREE),
    )
    .unwrap();

    assert_eq!(got.state, ThreadState::Ok);
}

#[test]
fn evaluate_off_linux_is_ok() {
    let got = evaluate(
        &HeldFiles::Unsupported,
        Some("thread-1"),
        Path::new(WORKTREE),
    )
    .unwrap();

    assert_eq!(got.state, ThreadState::Ok);
}

#[test]
fn evaluate_with_unreadable_process_files_keeps_the_previous_state() {
    assert!(
        evaluate(
            &HeldFiles::Unavailable,
            Some("thread-1"),
            Path::new(WORKTREE)
        )
        .is_none()
    );
}
