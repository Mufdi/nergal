use super::*;
use crate::models::{Session, SessionStatus};
use std::fs;

fn touch(dir: &Path, rel: &str) {
    let p = dir.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, "x").unwrap();
}

fn canon(p: &Path) -> PathBuf {
    fs::canonicalize(p).unwrap()
}

#[test]
fn an_existing_file_resolves_with_canonical_path_rel_alias_and_line() {
    let base = tempfile::tempdir().unwrap();
    touch(base.path(), "src/foo.ts");
    let got = resolve_terminal_path_in(base.path(), None, "src/foo.ts:42:7").unwrap();
    assert_eq!(
        got.path,
        canon(base.path()).join("src/foo.ts").to_string_lossy()
    );
    assert_eq!(got.rel, "src/foo.ts");
    assert_eq!(got.alias, base.path().join("src/foo.ts").to_string_lossy());
    assert_eq!(got.line, Some(42));
}

#[cfg(unix)]
#[test]
fn the_alias_keeps_the_raw_base_when_the_base_is_a_symlink() {
    let real = tempfile::tempdir().unwrap();
    touch(real.path(), "src/foo.ts");
    let holder = tempfile::tempdir().unwrap();
    let link = holder.path().join("linked");
    std::os::unix::fs::symlink(real.path(), &link).unwrap();
    let got = resolve_terminal_path_in(&link, None, "src/foo.ts").unwrap();
    assert_eq!(got.alias, link.join("src/foo.ts").to_string_lossy());
    assert_ne!(got.alias, got.path);
    assert_eq!(got.rel, "src/foo.ts");
}

#[test]
fn an_overflowing_line_suffix_stays_part_of_the_file_name() {
    let base = tempfile::tempdir().unwrap();
    assert_eq!(
        resolve_terminal_path_in(base.path(), None, "foo.ts:99999999999"),
        None
    );
    touch(base.path(), "foo.ts:99999999999");
    let got = resolve_terminal_path_in(base.path(), None, "foo.ts:99999999999").unwrap();
    assert_eq!(got.rel, "foo.ts:99999999999");
    assert_eq!(got.line, None);
}

#[test]
fn a_non_digit_suffix_is_part_of_the_name_and_an_empty_suffix_is_dropped() {
    let base = tempfile::tempdir().unwrap();
    touch(base.path(), "a:b.ts");
    touch(base.path(), "src/foo.ts");
    let colon = resolve_terminal_path_in(base.path(), None, "a:b.ts").unwrap();
    assert_eq!((colon.rel.as_str(), colon.line), ("a:b.ts", None));
    let trailing = resolve_terminal_path_in(base.path(), None, "src/foo.ts:").unwrap();
    assert_eq!((trailing.rel.as_str(), trailing.line), ("src/foo.ts", None));
}

#[test]
fn missing_file_is_not_a_link() {
    let base = tempfile::tempdir().unwrap();
    touch(base.path(), "src/foo.ts");
    assert_eq!(
        resolve_terminal_path_in(base.path(), None, "src/gone.ts:3"),
        None
    );
}

#[test]
fn path_outside_the_workspace_is_not_a_link() {
    let base = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    touch(outside.path(), "secret.ts");
    let outside_abs = outside
        .path()
        .join("secret.ts")
        .to_string_lossy()
        .into_owned();
    assert_eq!(
        resolve_terminal_path_in(base.path(), None, &outside_abs),
        None
    );
}

#[test]
fn parent_traversal_is_not_a_link() {
    let base = tempfile::tempdir().unwrap();
    touch(base.path(), "dir/inner.ts");
    assert_eq!(
        resolve_terminal_path_in(base.path(), None, "../secret.txt"),
        None
    );
    assert_eq!(
        resolve_terminal_path_in(base.path(), None, "dir/../../x"),
        None
    );
}

#[test]
fn directory_is_not_a_link() {
    let base = tempfile::tempdir().unwrap();
    touch(base.path(), "src/inner.ts");
    assert_eq!(resolve_terminal_path_in(base.path(), None, "src"), None);
    assert_eq!(resolve_terminal_path_in(base.path(), None, "src/"), None);
}

#[test]
fn tokens_with_no_name_resolve_to_none() {
    let base = tempfile::tempdir().unwrap();
    for token in ["", ":42"] {
        assert_eq!(
            resolve_terminal_path_in(base.path(), None, token),
            None,
            "token {token:?}"
        );
    }
}

#[test]
fn a_token_over_4096_characters_is_rejected() {
    let base = tempfile::tempdir().unwrap();
    touch(base.path(), "a");
    let token = format!("a{}", ":1".repeat(2048));
    assert_eq!(token.len(), 4097);
    assert_eq!(resolve_terminal_path_in(base.path(), None, &token), None);
}

#[cfg(unix)]
#[test]
fn a_symlink_pointing_outside_the_base_resolves_to_none() {
    let base = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    touch(outside.path(), "secret.ts");
    std::os::unix::fs::symlink(
        outside.path().join("secret.ts"),
        base.path().join("leak.ts"),
    )
    .unwrap();
    assert_eq!(resolve_terminal_path_in(base.path(), None, "leak.ts"), None);
}

#[test]
fn the_cwd_hint_wins_over_the_base_when_both_hold_the_file() {
    let base = tempfile::tempdir().unwrap();
    touch(base.path(), "a.ts");
    touch(base.path(), "sub/a.ts");
    let hint = base.path().join("sub");
    let got = resolve_terminal_path_in(base.path(), Some(&hint), "a.ts").unwrap();
    assert_eq!(got.rel, "sub/a.ts");
}

#[test]
fn a_cwd_hint_outside_the_base_is_ignored() {
    let base = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    touch(outside.path(), "x.ts");
    assert_eq!(
        resolve_terminal_path_in(base.path(), Some(outside.path()), "x.ts"),
        None
    );
    touch(base.path(), "x.ts");
    let got = resolve_terminal_path_in(base.path(), Some(outside.path()), "x.ts").unwrap();
    assert_eq!(got.rel, "x.ts");
}

#[cfg(unix)]
#[test]
fn a_cwd_hint_that_is_a_symlink_out_of_the_base_is_ignored() {
    let base = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    touch(outside.path(), "f.ts");
    let hint = base.path().join("escape");
    std::os::unix::fs::symlink(outside.path(), &hint).unwrap();
    assert_eq!(
        resolve_terminal_path_in(base.path(), Some(&hint), "f.ts"),
        None
    );
}

fn seed_session(db: &Database, id: &str, worktree: Option<&str>) {
    let s = Session {
        id: id.to_string(),
        name: id.to_string(),
        workspace_id: "w".into(),
        worktree_path: worktree.map(PathBuf::from),
        worktree_branch: worktree.map(|_| "feat/x".to_string()),
        merge_target: None,
        status: SessionStatus::Idle,
        created_at: 100,
        updated_at: 100,
        agent_id: "claude-code".into(),
        agent_internal_session_id: None,
        agent_capabilities: Vec::new(),
        worktree_pending_delete: false,
        pinned_note_paths: Vec::new(),
        launch_options: None,
        env_shells: Vec::new(),
        active_clickup_task_id: None,
        pinned_clickup_task_ids: Vec::new(),
        active_linear_issue_id: None,
        pinned_linear_issue_ids: Vec::new(),
    };
    db.create_session(&s).unwrap();
}

fn db() -> Database {
    let db = Database::open_in_memory().unwrap();
    db.create_workspace("w", "ws", "/repo").unwrap();
    db
}

#[test]
fn a_session_with_a_worktree_uses_it_as_the_base_and_one_without_uses_the_repo() {
    let db = db();
    seed_session(&db, "wt", Some("/wt/feat"));
    seed_session(&db, "root", None);
    assert_eq!(
        session_base_dir(&db, "wt"),
        Ok(Some(PathBuf::from("/wt/feat")))
    );
    assert_eq!(
        session_base_dir(&db, "root"),
        Ok(Some(PathBuf::from("/repo")))
    );
}

#[test]
fn an_unknown_session_is_a_miss_not_an_error() {
    assert_eq!(session_base_dir(&db(), "nope"), Ok(None));
}

#[test]
fn a_failing_database_is_an_error_not_a_miss() {
    let db = db();
    db.conn()
        .execute("ALTER TABLE sessions RENAME TO sessions_gone", [])
        .unwrap();
    assert!(session_base_dir(&db, "any").is_err());
}
