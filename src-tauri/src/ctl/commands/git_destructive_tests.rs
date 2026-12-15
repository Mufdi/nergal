use std::path::{Path, PathBuf};

use serde_json::json;

use super::git_files_support::*;

struct Setup {
    gf: Gf,
    repo: PathBuf,
    w1: PathBuf,
    remote: PathBuf,
}

fn setup(control: crate::config::AgentControlConfig) -> Setup {
    let gf = Gf::new(control);
    let repo = gf.workspace("W1");
    let remote = gf.root().join("remote.git");
    std::fs::create_dir_all(&remote).unwrap();
    git(&remote, &["init", "-q", "--bare", "-b", "main"]);
    git(
        &repo,
        &["remote", "add", "origin", &remote.to_string_lossy()],
    );
    let w1 = gf.worktree_session("S1", "W1", &repo, "nergal/one");
    std::fs::write(w1.join("a.txt"), "1\n").unwrap();
    git(&w1, &["add", "a.txt"]);
    git(&w1, &["commit", "-q", "-m", "work"]);
    Setup {
        gf,
        repo,
        w1,
        remote,
    }
}

fn remote_has(remote: &Path, branch: &str) -> bool {
    std::process::Command::new("git")
        .args([
            "rev-parse",
            "--verify",
            "-q",
            &format!("refs/heads/{branch}"),
        ])
        .current_dir(remote)
        .output()
        .unwrap()
        .status
        .success()
}

#[tokio::test]
async fn push_asks_while_free_mode_is_off() {
    let s = setup(ON);
    s.gf.allow();

    let out = s.gf.run(&caller("S1"), "git.push", json!({})).await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(s.gf.prompts(), 1);
    assert_eq!(s.gf.host().confirm_prompts()[0].command, "git.push");
    assert!(remote_has(&s.remote, "nergal/one"));
}

#[tokio::test]
async fn push_denied_runs_nothing() {
    let s = setup(ON);
    s.gf.deny();

    let out = s.gf.run(&caller("S1"), "git.push", json!({})).await;

    assert_eq!(reason(&out), "confirmation_denied", "{out}");
    assert!(!remote_has(&s.remote, "nergal/one"));
}

#[tokio::test]
async fn push_in_free_mode() {
    let s = setup(FREE);

    let first = s.gf.run(&caller("S1"), "git.push", json!({})).await;
    let second = s.gf.run(&caller("S1"), "git.push", json!({})).await;

    assert_eq!(first["result"]["pushed"], true, "{first}");
    assert_eq!(second["result"]["pushed"], false, "{second}");
    assert_eq!(s.gf.prompts(), 0);
    assert!(remote_has(&s.remote, "nergal/one"));
}

#[tokio::test]
async fn complete_a_pending_merge_asks() {
    let s = setup(ON);
    std::fs::write(s.repo.join("m.txt"), "m\n").unwrap();
    git(&s.repo, &["add", "m.txt"]);
    git(&s.repo, &["commit", "-q", "-m", "on main"]);
    git(&s.w1, &["merge", "--no-ff", "--no-commit", "main"]);
    s.gf.allow();

    let out =
        s.gf.run(&caller("S1"), "git.complete-merge", json!({}))
            .await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(s.gf.prompts(), 1);
    assert_eq!(
        git(&s.w1, &["rev-list", "--parents", "-n", "1", "HEAD"])
            .split(' ')
            .count(),
        3
    );
}

#[tokio::test]
async fn local_squash_merge_reports_a_conflict() {
    let s = setup(ON);
    std::fs::write(s.repo.join("README.md"), "main side\n").unwrap();
    git(&s.repo, &["commit", "-q", "-am", "main edit"]);
    std::fs::write(s.w1.join("README.md"), "branch side\n").unwrap();
    git(&s.w1, &["commit", "-q", "-am", "branch edit"]);
    s.gf.allow();

    let out =
        s.gf.run(&caller("S1"), "git.merge", json!({"target_branch": "main"}))
            .await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(out["result"]["conflict"], true);
    assert_eq!(s.gf.prompts(), 1);
}

#[tokio::test]
async fn a_failed_local_merge_is_not_ok() {
    let s = setup(ON);
    s.gf.allow();

    let out =
        s.gf.run(
            &caller("S1"),
            "git.merge",
            json!({"target_branch": "no-such-branch"}),
        )
        .await;

    assert_eq!(reason(&out), "failed", "{out}");
    let rows = s.gf.env.rows();
    let row = rows.iter().find(|r| r.command == "git.merge").unwrap();
    assert_eq!(row.outcome, "error");
    assert_eq!(row.error_reason.as_deref(), Some("failed"));
}
