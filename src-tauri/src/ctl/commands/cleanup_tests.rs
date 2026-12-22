use serde_json::json;

use super::git_files_support::*;
use crate::commands::CleanupResult;

fn setup() -> (Gf, std::path::PathBuf) {
    let gf = Gf::new(ON);
    let repo = gf.workspace("W1");
    gf.session("S0", "W1");
    let worktree = gf.worktree_session("S2", "W1", &repo, "nergal/two");
    (gf, worktree)
}

fn cleaned() -> CleanupResult {
    CleanupResult {
        deleted: true,
        warnings: vec![],
        archived_plans_path: None,
    }
}

#[tokio::test]
async fn cleanup_after_allow() {
    let (gf, _worktree) = setup();
    gf.host().set_cleanup(|_| Ok(cleaned()));
    gf.host()
        .script_frontend("session.removed", vec![Ok(json!({}))]);
    gf.allow();

    let out = gf
        .run(
            &caller("S0"),
            "session.cleanup-merged",
            json!({"session_id": "S2"}),
        )
        .await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(gf.host().cleanup_calls(), ["S2"]);
    let removed = gf.host().calls_to("session.removed");
    assert_eq!(removed.len(), 1);
}

#[tokio::test]
async fn cleanup_of_the_caller_s_own_session() {
    let (gf, _worktree) = setup();

    let out = gf
        .run(
            &caller("S2"),
            "session.cleanup-merged",
            json!({"session_id": "S2"}),
        )
        .await;

    assert_eq!(reason(&out), "self_target", "{out}");
    assert_eq!(gf.prompts(), 0);
    assert!(gf.host().cleanup_calls().is_empty());
}

#[tokio::test]
async fn cleanup_without_a_session_id_is_invalid() {
    let (gf, _worktree) = setup();

    let out = gf
        .run(&caller("S0"), "session.cleanup-merged", json!({}))
        .await;

    assert_eq!(reason(&out), "invalid_args", "{out}");
    assert_eq!(gf.prompts(), 0);
}

#[tokio::test]
async fn the_dialog_shows_what_is_lost() {
    let (gf, worktree) = setup();
    for n in 0..3 {
        std::fs::write(worktree.join(format!("c{n}.txt")), "c\n").unwrap();
        git(&worktree, &["add", "."]);
        git(&worktree, &["commit", "-q", "-m", &format!("c{n}")]);
    }
    std::fs::write(worktree.join("dirty.txt"), "d\n").unwrap();
    gf.host().set_cleanup(|_| Ok(cleaned()));
    gf.deny();

    let out = gf
        .run(
            &caller("S0"),
            "session.cleanup-merged",
            json!({"session_id": "S2"}),
        )
        .await;

    assert_eq!(reason(&out), "confirmation_denied", "{out}");
    let text = format!("{:?}", gf.details(0));
    assert!(text.contains("3 commits not in main"), "{text}");
    assert!(text.contains("uncommitted changes: yes"), "{text}");
    assert!(gf.host().cleanup_calls().is_empty());
}

#[tokio::test]
async fn last_root_session_is_refused() {
    let gf = Gf::new(ON);
    let repo = gf.workspace("W1");
    let worktree = gf.worktree_session("S2", "W1", &repo, "nergal/two");
    gf.session("S0", "W1");

    let out = gf
        .run(
            &external_caller(),
            "session.cleanup-merged",
            json!({"session_id": "S0"}),
        )
        .await;

    assert_eq!(reason(&out), "failed", "{out}");
    assert!(
        out["error"]["message"]
            .as_str()
            .unwrap_or_default()
            .contains("last repo-root session"),
        "{out}"
    );
    assert_eq!(gf.prompts(), 0, "a refusal does not ask");
    assert!(gf.host().cleanup_calls().is_empty());
    assert!(worktree.exists());
    assert!(
        gf.env
            .ctx
            .with_db(|db| db.find_session("S0"))
            .unwrap()
            .is_some()
    );
}

#[tokio::test]
async fn cleanup_with_the_window_not_ready() {
    let (gf, _worktree) = setup();
    gf.host().set_ready(false);

    let out = gf
        .run(
            &caller("S0"),
            "session.cleanup-merged",
            json!({"session_id": "S2"}),
        )
        .await;

    assert_eq!(reason(&out), "frontend_unavailable", "{out}");
    assert_eq!(gf.prompts(), 0);
    assert!(gf.host().cleanup_calls().is_empty());
}

#[tokio::test]
async fn worktree_removal_fails() {
    let (gf, _worktree) = setup();
    gf.host()
        .set_cleanup(|_| Err("could not remove the worktree".to_string()));
    gf.allow();

    let out = gf
        .run(
            &caller("S0"),
            "session.cleanup-merged",
            json!({"session_id": "S2"}),
        )
        .await;

    assert_eq!(reason(&out), "failed", "{out}");
    assert!(out.to_string().contains("could not remove the worktree"));
    assert!(gf.host().calls_to("session.removed").is_empty());
}
