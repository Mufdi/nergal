use serde_json::json;

use super::git_files_support::*;
use crate::ctl::fake_host::{read_config, session_row, write_config};

fn setup() -> (Gf, std::path::PathBuf) {
    let gf = Gf::new(ON);
    let repo = gf.workspace("W1");
    gf.session("S1", "W1");
    (gf, repo)
}

fn listed_sha(listing: &serde_json::Value, branch: &str) -> String {
    listing["result"]["branches"]
        .as_array()
        .and_then(|rows| rows.iter().find(|row| row["name"] == branch))
        .and_then(|row| row["sha"].as_str())
        .unwrap_or_default()
        .to_string()
}

#[tokio::test]
async fn list_then_delete_with_the_listed_sha() {
    let (gf, repo) = setup();
    git(&repo, &["checkout", "-q", "-b", "nergal/old"]);
    std::fs::write(repo.join("old.txt"), "old\n").unwrap();
    git(&repo, &["add", "old.txt"]);
    git(&repo, &["commit", "-q", "-m", "old work"]);
    git(&repo, &["checkout", "-q", "main"]);
    let listing = gf
        .run(&caller("S1"), "branch.list", json!({"workspace_id": "W1"}))
        .await;
    let sha = listed_sha(&listing, "nergal/old");
    gf.allow();

    let out = gf
        .run(
            &caller("S1"),
            "branch.delete",
            json!({"workspace_id": "W1", "branch": "nergal/old", "expected_sha": sha}),
        )
        .await;

    assert_eq!(listing["ok"], true, "{listing}");
    assert!(!sha.is_empty(), "{listing}");
    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(git(&repo, &["branch", "--list", "nergal/old"]), "");
    let record = std::fs::read_to_string(gf.dirs.data_dir.join("deleted-branches.log")).unwrap();
    assert!(
        record.contains("nergal/old") && record.contains(&sha),
        "{record}"
    );
}

#[tokio::test]
async fn the_restore_record_is_written_for_a_ctl_delete() {
    let (gf, repo) = setup();
    git(&repo, &["checkout", "-q", "-b", "nergal/old"]);
    std::fs::write(repo.join("old.txt"), "old\n").unwrap();
    git(&repo, &["add", "old.txt"]);
    git(&repo, &["commit", "-q", "-m", "old work"]);
    git(&repo, &["checkout", "-q", "main"]);
    let listing = gf
        .run(&caller("S1"), "branch.list", json!({"workspace_id": "W1"}))
        .await;
    let sha = listed_sha(&listing, "nergal/old");
    gf.allow();

    let out = gf
        .run(
            &caller("S1"),
            "branch.delete",
            json!({"workspace_id": "W1", "branch": "nergal/old", "expected_sha": sha}),
        )
        .await;

    assert_eq!(out["ok"], true, "{out}");
    let record = std::fs::read_to_string(gf.dirs.data_dir.join("deleted-branches.log")).unwrap();
    let last = record.lines().last().unwrap_or_default();
    assert!(last.contains(&repo.display().to_string()), "{last}");
    assert!(last.ends_with(&format!("\tnergal/old\t{sha}")), "{last}");
}

#[tokio::test]
async fn delete_without_expected_sha() {
    let (gf, repo) = setup();
    git(&repo, &["branch", "nergal/old"]);

    let out = gf
        .run(
            &caller("S1"),
            "branch.delete",
            json!({"workspace_id": "W1", "branch": "nergal/old"}),
        )
        .await;

    assert_eq!(reason(&out), "invalid_args", "{out}");
    assert_eq!(gf.prompts(), 0);
    assert_eq!(
        git(&repo, &["branch", "--list", "nergal/old"]),
        "nergal/old"
    );
}

#[tokio::test]
async fn delete_through_ctl_keeps_the_sha_guard() {
    let (gf, repo) = setup();
    git(&repo, &["branch", "nergal/old"]);
    let listing = gf
        .run(&caller("S1"), "branch.list", json!({"workspace_id": "W1"}))
        .await;
    let listed = listed_sha(&listing, "nergal/old");
    git(&repo, &["checkout", "-q", "nergal/old"]);
    std::fs::write(repo.join("moved.txt"), "x\n").unwrap();
    git(&repo, &["add", "moved.txt"]);
    git(&repo, &["commit", "-q", "-m", "move"]);
    git(&repo, &["checkout", "-q", "main"]);
    let moved_to = git(&repo, &["rev-parse", "nergal/old"]);
    gf.allow();

    let out = gf
        .run(
            &caller("S1"),
            "branch.delete",
            json!({"workspace_id": "W1", "branch": "nergal/old", "expected_sha": listed}),
        )
        .await;

    assert_ne!(listed, moved_to);
    assert_eq!(out["result"]["kind"], "kept", "{out}");
    assert!(out.to_string().contains("changed"), "{out}");
    assert_eq!(git(&repo, &["rev-parse", "nergal/old"]), moved_to);
}

#[tokio::test]
async fn the_branch_moved_since_the_list() {
    let (gf, repo) = setup();
    git(&repo, &["branch", "nergal/old"]);
    let listing = gf
        .run(&caller("S1"), "branch.list", json!({"workspace_id": "W1"}))
        .await;
    let sha = listed_sha(&listing, "nergal/old");
    git(&repo, &["checkout", "-q", "nergal/old"]);
    std::fs::write(repo.join("moved.txt"), "x\n").unwrap();
    git(&repo, &["add", "moved.txt"]);
    git(&repo, &["commit", "-q", "-m", "move"]);
    git(&repo, &["checkout", "-q", "main"]);
    gf.allow();

    let out = gf
        .run(
            &caller("S1"),
            "branch.delete",
            json!({"workspace_id": "W1", "branch": "nergal/old", "expected_sha": sha}),
        )
        .await;

    assert!(out.to_string().contains("changed"), "{out}");
    assert_eq!(
        git(&repo, &["branch", "--list", "nergal/old"]),
        "nergal/old"
    );
}

#[tokio::test]
async fn not_a_nergal_branch() {
    let (gf, _repo) = setup();

    let out = gf
        .run(
            &caller("S1"),
            "branch.commits",
            json!({"workspace_id": "W1", "branch": "main"}),
        )
        .await;

    assert_eq!(out["ok"], false, "{out}");
    assert!(
        out.to_string().contains("is not a Nergal branch name"),
        "{out}"
    );
}

#[tokio::test]
async fn open_a_session_on_a_branch() {
    let (gf, repo) = setup();
    git(&repo, &["branch", "nergal/feature"]);
    gf.host().set_open_branch(|workspace, branch| {
        assert_eq!((workspace, branch), ("W1", "nergal/feature"));
        Ok(session_row("S-new", "W1", "feature"))
    });
    gf.host()
        .script_frontend("session.activate-new", vec![Ok(json!({}))]);

    let out = gf
        .run(
            &caller("S1"),
            "branch.open-session",
            json!({"workspace_id": "W1", "branch": "nergal/feature"}),
        )
        .await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(out["result"]["session_id"], "S-new");
    assert_eq!(out["result"]["opened"], true);
    assert_eq!(gf.host().calls_to("session.activate-new").len(), 1);
}

#[tokio::test]
async fn open_session_with_the_window_not_ready() {
    let (gf, _repo) = setup();
    gf.host().set_ready(false);

    let out = gf
        .run(
            &caller("S1"),
            "branch.open-session",
            json!({"workspace_id": "W1", "branch": "nergal/feature"}),
        )
        .await;

    assert_eq!(reason(&out), "frontend_unavailable", "{out}");
    assert_eq!(gf.prompts(), 0);
    assert!(gf.host().open_branch_calls().is_empty());
}

#[tokio::test]
async fn open_session_at_the_worktree_cap_is_refused_before_any_build() {
    let (gf, _repo) = setup();
    let mut cfg = read_config(&gf.env.config_path);
    cfg.agent_spawned_worktrees.soft_worktree_cap = 8;
    write_config(&gf.env.config_path, &cfg);
    gf.host().set_worktree_count(Some(8));

    let out = gf
        .run(
            &caller("S1"),
            "branch.open-session",
            json!({"workspace_id": "W1", "branch": "nergal/feature"}),
        )
        .await;

    assert_eq!(reason(&out), "worktree_limit", "{out}");
    assert!(gf.host().open_branch_calls().is_empty());
}

#[tokio::test]
async fn a_branch_starting_with_a_dash_is_invalid() {
    let (gf, _repo) = setup();

    let out = gf
        .run(
            &caller("S1"),
            "branch.open-session",
            json!({"workspace_id": "W1", "branch": "-x"}),
        )
        .await;

    assert_eq!(reason(&out), "invalid_args", "{out}");
    assert!(gf.host().open_branch_calls().is_empty());
}
