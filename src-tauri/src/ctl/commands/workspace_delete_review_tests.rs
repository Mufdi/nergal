use std::path::{Path, PathBuf};

use crate::ctl::fake_host::session_row;
use crate::ctl::sessions_layout_support::*;
use serde_json::{Value, json};

fn git(dir: &Path, args: &[&str]) {
    let out = std::process::Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// W1 with one worktree session `S1` in the folder `docs`.
fn workspace(sl: &SlEnv, name: &str) -> PathBuf {
    let repo = sl.git_workspace("W1");
    let worktree = repo.join(".worktrees/docs");
    git(
        &repo,
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            "nergal/docs",
            &worktree.to_string_lossy(),
        ],
    );
    let mut row = session_row("S1", "W1", name);
    row.worktree_path = Some(worktree.clone());
    row.worktree_branch = Some("nergal/docs".to_string());
    sl.ctx().with_db(|db| db.create_session(&row)).unwrap();
    sl.fake().script_frontend(
        "ui.workspace-delete",
        vec![Ok(json!({"scheduled": true, "finalizes_in_ms": 7000}))],
    );
    worktree
}

async fn delete(sl: &SlEnv) -> Value {
    sl.run(
        &external(),
        "workspace.delete",
        json!({"workspace_id": "W1"}),
    )
    .await
}

fn values(sl: &SlEnv, label: &str) -> Vec<String> {
    assert_eq!(sl.fake().confirm_prompts().len(), 1);
    sl.fake().confirm_prompts()[0]
        .details
        .iter()
        .filter(|line| line.label == label)
        .map(|line| line.value.clone())
        .collect()
}

#[tokio::test]
async fn the_agent_dialog_always_shows_the_folder() {
    let sl = SlEnv::new(ON);
    let docs = workspace(&sl, &"n".repeat(200));
    std::fs::write(docs.join("new.txt"), "new\n").unwrap();

    let out = delete(&sl).await;

    assert_eq!(out["ok"], true, "{out}");
    let lines = values(&sl, "Uncommitted changes");
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].contains("(docs)"), "{lines:?}");
}

#[tokio::test]
async fn the_agent_dialog_names_both_kinds_of_loss_and_accepts_the_session_once() {
    let sl = SlEnv::new(ON);
    let docs = workspace(&sl, "docs");
    git(&docs, &["checkout", "-q", "--detach"]);
    git(&docs, &["commit", "-q", "--allow-empty", "-m", "detached"]);
    std::fs::write(docs.join("scratch.txt"), "scratch\n").unwrap();

    let out = delete(&sl).await;

    assert_eq!(out["ok"], true, "{out}");
    for label in ["Uncommitted changes", "Commits on no branch"] {
        assert_eq!(
            values(&sl, label),
            vec!["docs (docs)".to_string()],
            "{label}"
        );
    }
    let calls = sl.fake().calls_to("ui.workspace-delete");
    assert_eq!(calls[0].args["accepted_loss_session_ids"], json!(["S1"]));
}
