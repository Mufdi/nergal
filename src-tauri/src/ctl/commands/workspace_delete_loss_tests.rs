use std::path::{Path, PathBuf};
use std::time::Duration;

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

fn add_session(sl: &SlEnv, repo: &Path, id: &str, name: &str) -> PathBuf {
    let worktree = repo.join(".worktrees").join(name);
    let branch = format!("nergal/{name}");
    git(
        repo,
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            &branch,
            &worktree.to_string_lossy(),
        ],
    );
    let mut row = session_row(id, "W1", name);
    row.worktree_path = Some(worktree.clone());
    row.worktree_branch = Some(branch);
    sl.ctx().with_db(|db| db.create_session(&row)).unwrap();
    worktree
}

/// W1 with `docs` (S1) holding a local commit and an untracked file, and `api` (S2) clean on a
/// published branch. The commit keeps `nergal/docs` out of the branches the deletion deletes.
fn workspace(sl: &SlEnv) {
    let repo = sl.git_workspace("W1");
    let docs = add_session(sl, &repo, "S1", "docs");
    git(&docs, &["commit", "-q", "--allow-empty", "-m", "local"]);
    std::fs::write(docs.join("new.txt"), "new\n").unwrap();
    add_session(sl, &repo, "S2", "api");
    git(
        &repo,
        &["update-ref", "refs/remotes/origin/nergal/api", "nergal/api"],
    );
    sl.fake().script_frontend(
        "ui.workspace-delete",
        vec![Ok(json!({"scheduled": true, "finalizes_in_ms": 7000}))],
    );
}

async fn delete(sl: &SlEnv) -> Value {
    sl.run(
        &external(),
        "workspace.delete",
        json!({"workspace_id": "W1"}),
    )
    .await
}

/// (label, value) of every line of the only dialog.
fn lines(sl: &SlEnv) -> Vec<(String, String)> {
    assert_eq!(sl.fake().confirm_prompts().len(), 1);
    sl.fake().confirm_prompts()[0]
        .details
        .iter()
        .map(|line| (line.label.clone(), line.value.clone()))
        .collect()
}

fn accepted(sl: &SlEnv) -> Value {
    let calls = sl.fake().calls_to("ui.workspace-delete");
    assert_eq!(calls.len(), 1);
    calls[0].args["accepted_loss_session_ids"].clone()
}

#[tokio::test]
async fn the_agent_dialog_names_the_work_that_would_be_lost() {
    let sl = SlEnv::new(ON);
    workspace(&sl);

    let out = delete(&sl).await;

    assert_eq!(out["ok"], true, "{out}");
    let lines = lines(&sl);
    let values = |label: &str| -> Vec<&str> {
        lines
            .iter()
            .filter(|(l, _)| l == label)
            .map(|(_, v)| v.as_str())
            .collect()
    };
    let uncommitted = values("Uncommitted changes");
    assert_eq!(uncommitted.len(), 1, "{lines:?}");
    assert!(uncommitted[0].contains("docs"), "{lines:?}");
    let branches = values("Deletes branch");
    assert_eq!(branches.len(), 1, "{lines:?}");
    assert!(branches[0].contains("nergal/api"), "{lines:?}");
}

#[tokio::test]
async fn allow_accepts_only_the_worktrees_the_dialog_named() {
    let sl = SlEnv::new(ON);
    workspace(&sl);

    let out = delete(&sl).await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(accepted(&sl), json!(["S1"]));
}

#[tokio::test]
async fn the_agent_dialog_opens_when_the_check_fails() {
    for gives_no_answer in [false, true] {
        let sl = SlEnv::new(ON);
        workspace(&sl);
        let pool = sl.ctx().ctl.pools.local.clone();
        let _held = if gives_no_answer {
            let all = u32::try_from(pool.available_permits()).unwrap();
            Some(pool.clone().acquire_many_owned(all).await.unwrap())
        } else {
            pool.close();
            None
        };
        tokio::time::pause();
        let started = tokio::time::Instant::now();

        let out = delete(&sl).await;
        let waited = started.elapsed();
        tokio::time::resume();

        assert_eq!(out["ok"], true, "{out}");
        let lines = lines(&sl);
        assert!(
            lines
                .iter()
                .any(|(label, value)| label == "Worktrees" && value.starts_with("not checked")),
            "{lines:?}"
        );
        assert_eq!(accepted(&sl), json!([]));
        if gives_no_answer {
            assert!(
                (Duration::from_secs(10)..Duration::from_secs(11)).contains(&waited),
                "{waited:?}"
            );
        }
    }
}

#[tokio::test]
async fn free_mode_accepts_no_loss() {
    let sl = SlEnv::new(FREE);
    workspace(&sl);
    sl.ctx().ctl.pools.local.close();

    let out = delete(&sl).await;

    assert_eq!(out["ok"], true, "{out}");
    assert!(sl.fake().confirm_prompts().is_empty());
    assert_eq!(accepted(&sl), json!([]));
}
