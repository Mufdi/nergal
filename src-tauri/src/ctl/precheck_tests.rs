use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use serde_json::json;

use crate::ctl::commands::git_files_support::*;
use crate::ctl::fake_host::ConfirmStep;
use crate::ctl::host::ConfirmOutcome;

fn setup(control: crate::config::AgentControlConfig) -> (Gf, std::path::PathBuf) {
    let gf = Gf::new(control);
    let repo = gf.workspace("W1");
    let worktree = gf.worktree_session("S1", "W1", &repo, "nergal/x");
    (gf, worktree)
}

#[tokio::test]
async fn a_call_that_cannot_succeed_does_not_ask() {
    let (mut gf, _worktree) = setup(ON);
    gf.use_gh(gf.root().join("missing-gh"));
    gf.session("S2", "W1");

    let cases = [
        (
            "file.write",
            json!({"path": ".git/hooks/pre-commit", "content": "x"}),
            "path_denied",
        ),
        ("plan.approve", json!({}), "no_pending_review"),
        (
            "git.stage",
            json!({"path": "a", "all": true}),
            "invalid_args",
        ),
        (
            "pr.create",
            json!({"title": "t", "body": "b"}),
            "gh_unavailable",
        ),
        (
            "git.pull-target",
            json!({"target": "--allow-unrelated-histories"}),
            "invalid_args",
        ),
        (
            "session.cleanup-merged",
            json!({"session_id": "S1"}),
            "self_target",
        ),
    ];
    for (command, args, expected) in cases {
        let out = gf.run(&caller("S1"), command, args).await;
        assert_eq!(reason(&out), expected, "{command}: {out}");
    }

    assert_eq!(gf.prompts(), 0, "no confirm was shown for a doomed call");
}

#[tokio::test]
async fn the_dialog_names_the_target() {
    let (gf, _worktree) = setup(ON);
    gf.deny();

    gf.run(&caller("S1"), "git.push", json!({})).await;

    let details = gf.details(0);
    assert!(
        details.iter().any(|(_, value)| value.contains("S1")),
        "{details:?}"
    );
    assert!(
        details.iter().any(|(_, value)| value.contains("nergal/x")),
        "{details:?}"
    );
}

#[tokio::test]
async fn file_content_is_not_logged() {
    let (gf, _worktree) = setup(FREE);

    gf.run(
        &caller("S1"),
        "file.write",
        json!({"path": ".env", "content": "TOKEN=abc123"}),
    )
    .await;
    gf.run(
        &caller("S1"),
        "plan.save",
        json!({"content": "secret plan text"}),
    )
    .await;

    let rows = gf.env.rows();
    let write = rows.iter().find(|row| row.command == "file.write").unwrap();
    assert!(
        write.args_summary.contains("***(12 bytes)"),
        "{}",
        write.args_summary
    );
    assert!(
        !write.args_summary.contains("TOKEN"),
        "{}",
        write.args_summary
    );
    for row in rows.iter().filter(|row| row.command == "plan.save") {
        assert!(!row.args_summary.contains("secret plan text"));
    }
}

#[tokio::test]
async fn a_blocking_precheck_that_hangs_times_out() {
    let (mut gf, worktree) = setup(ON);
    gf.use_pools(0, 4);

    let started = std::time::Instant::now();
    let out = gf
        .run(
            &external_caller(),
            "session.cleanup-merged",
            json!({"session_id": "S1"}),
        )
        .await;

    assert_eq!(reason(&out), "command_timeout", "{out}");
    assert!(started.elapsed() < std::time::Duration::from_secs(40));
    assert_eq!(gf.prompts(), 0);
    assert!(worktree.exists());
}

#[tokio::test]
async fn gh_available_starts_no_process() {
    let (mut gf, _worktree) = setup(ON);
    let marker = gf.root().join("gh-ran");
    let gh = gf.stub_gh(&format!("touch '{}'", marker.display()));
    gf.use_gh(gh);
    gf.deny();

    gf.run(
        &caller("S1"),
        "pr.create",
        json!({"title": "t", "body": "b"}),
    )
    .await;

    assert!(
        !marker.exists(),
        "the availability check only stats the binary"
    );
}

#[tokio::test]
async fn pr_status_with_a_missing_gh_is_not_refused_by_the_precheck() {
    let (mut gf, _worktree) = setup(ON);
    gf.use_gh(gf.root().join("missing-gh"));

    let out = gf.run(&caller("S1"), "pr.status", json!({})).await;

    assert_ne!(reason(&out), "gh_unavailable", "{out}");
}

#[tokio::test]
async fn the_target_changed_between_dialog_and_allow() {
    let (gf, _worktree) = setup(ON);
    let repo = gf.root().join("repo-W1");
    let touched = Arc::new(AtomicBool::new(false));
    let seen = touched.clone();
    let env_ctx_db = gf.env.ctx.db.clone();
    gf.script(ConfirmStep::Do(
        Box::new(move || {
            let db = env_ctx_db.lock().unwrap();
            let _ = db.update_worktree_branch("S1", "nergal/other");
            seen.store(true, Ordering::SeqCst);
        }),
        ConfirmOutcome::Allow,
    ));

    let out = gf.run(&caller("S1"), "git.push", json!({})).await;

    assert!(touched.load(Ordering::SeqCst));
    assert_eq!(reason(&out), "target_changed", "{out}");
    let _ = repo;
}
