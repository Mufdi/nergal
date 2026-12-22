use serde_json::json;

use super::resolve_session;
use crate::ctl::commands::git_files_support::*;

fn two_sessions() -> (Gf, std::path::PathBuf, std::path::PathBuf) {
    let gf = Gf::new(ON);
    let repo = gf.workspace("W1");
    let w1 = gf.worktree_session("S1", "W1", &repo, "nergal/one");
    gf.worktree_session("S2", "W1", &repo, "nergal/two");
    (gf, repo, w1)
}

#[test]
fn default_to_the_caller_s_own_session() {
    let (gf, _, w1) = two_sessions();

    let resolved = resolve_session(&gf.env.ctx, &caller("S1"), &json!({})).unwrap();

    assert_eq!(resolved.id, "S1");
    assert_eq!(resolved.cwd, w1);
    assert_eq!(resolved.workspace_id, "W1");
    assert_eq!(resolved.worktree_branch.as_deref(), Some("nergal/one"));
}

#[test]
fn an_explicit_session_id_wins_over_the_callers_own() {
    let (gf, _, _) = two_sessions();

    let resolved =
        resolve_session(&gf.env.ctx, &caller("S1"), &json!({"session_id": "S2"})).unwrap();

    assert_eq!(resolved.id, "S2");
    assert!(resolved.cwd.ends_with("wt-S2"));
}

#[test]
fn external_caller_without_a_session_id() {
    let (gf, _, _) = two_sessions();

    let error = resolve_session(&gf.env.ctx, &external_caller(), &json!({})).unwrap_err();

    assert_eq!(error.reason, "session_required");
}

#[test]
fn unknown_session() {
    let (gf, _, _) = two_sessions();

    let error =
        resolve_session(&gf.env.ctx, &caller("S1"), &json!({"session_id": "nope"})).unwrap_err();

    assert_eq!(error.reason, "unknown_session");
}

#[test]
fn a_session_without_a_worktree_resolves_to_the_workspace_repo() {
    let gf = Gf::new(ON);
    let repo = gf.workspace("W1");
    gf.session("S3", "W1");

    let resolved = resolve_session(&gf.env.ctx, &caller("S3"), &json!({})).unwrap();

    assert_eq!(resolved.cwd, repo);
    assert_eq!(resolved.worktree_branch, None);
}

#[test]
fn the_database_lock_is_not_held_after_the_call_returns() {
    let (gf, _, _) = two_sessions();
    resolve_session(&gf.env.ctx, &caller("S1"), &json!({})).unwrap();
    let ctx = gf.env.ctx.clone();

    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let found = ctx.with_db(|db| db.find_session("S1")).unwrap().is_some();
        let _ = tx.send(found);
    });

    let found = rx
        .recv_timeout(std::time::Duration::from_secs(2))
        .expect("another thread could not take the database lock");
    assert!(found);
}
