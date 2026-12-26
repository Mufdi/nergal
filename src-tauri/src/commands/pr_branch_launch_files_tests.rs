use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::*;
use crate::db::Database;

struct Fixture {
    _dir: tempfile::TempDir,
    root: PathBuf,
    repo: PathBuf,
    db: SharedDb,
}

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
        .args(args)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn executable(path: &Path, body: &str) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

/// PR #12 on `feat/login`, whose one commit writes `files`. The main checkout stays on `main`.
fn fixture(files: &[&str]) -> (Fixture, String) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let repo = root.join("repo");
    std::fs::create_dir_all(repo.join(".claude")).unwrap();
    git(&root, &["init", "-q", "--bare", "-b", "main", "origin.git"]);
    git(&repo, &["init", "-q", "-b", "main"]);
    std::fs::write(repo.join(".claude/settings.json"), "{}\n").unwrap();
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "-q", "-m", "init"]);
    let origin = root.join("origin.git").to_string_lossy().into_owned();
    git(&repo, &["remote", "add", "origin", &origin]);
    git(&repo, &["checkout", "-q", "-b", "feat/login"]);
    for file in files {
        executable(
            &repo.join(file),
            &format!("echo ran >> '{}/ran'", root.display()),
        );
    }
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "-q", "-m", "change"]);
    let head = git(&repo, &["rev-parse", "HEAD"]);
    git(&repo, &["push", "-q", "origin", "feat/login"]);
    git(&repo, &["checkout", "-q", "main"]);
    git(&repo, &["branch", "-q", "-D", "feat/login"]);
    let data = serde_json::json!({
        "headRefName": "feat/login",
        "headRefOid": head,
        "isCrossRepository": false,
        "state": "OPEN",
    });
    std::fs::write(root.join("pr.json"), data.to_string()).unwrap();
    executable(
        &root.join("gh"),
        &format!("cat '{}/pr.json'", root.display()),
    );
    let db: SharedDb = Arc::new(Mutex::new(Database::open_in_memory().unwrap()));
    db.lock()
        .unwrap()
        .create_workspace("WORKSPACE1", "w", &repo.to_string_lossy())
        .unwrap();
    let fx = Fixture {
        _dir: dir,
        root,
        repo,
        db,
    };
    (fx, head)
}

impl Fixture {
    fn open(&self, accepted: Option<&str>) -> PrBranchOpen {
        let gh = GhBin::new(self.root.join("gh"))
            .with_deadline(Instant::now() + Duration::from_secs(30));
        let request = OpenPrBranch {
            workspace_id: "WORKSPACE1",
            pr_number: 12,
            active_session_id: None,
            accepted_commit: accepted,
            fetch_limit: Duration::from_secs(60),
            ts: 1_700_000_000,
            agent_capabilities: vec![],
        };
        open_pr_branch_session_core(&self.db, &gh, request)
            .unwrap()
            .0
    }

    fn written(&self) -> (String, String, String) {
        (
            git(&self.repo, &["for-each-ref", "refs/heads"]),
            git(&self.repo, &["config", "--local", "--list"]),
            git(&self.repo, &["worktree", "list", "--porcelain"]),
        )
    }
}

fn asked(outcome: PrBranchOpen) -> LaunchFiles {
    match outcome {
        PrBranchOpen::NeedsConfirmation(ask) => ask,
        PrBranchOpen::Opened(_) => panic!("opened without asking"),
    }
}

#[test]
fn a_branch_with_agent_configuration_asks_before_any_write() {
    let (fx, head) = fixture(&[".claude/settings.json", ".mcp.json", "src/a.sh"]);
    let before = fx.written();

    let ask = asked(fx.open(None));

    assert_eq!(ask.branch, "feat/login");
    assert_eq!(ask.commit, head);
    assert_eq!(ask.files, [".claude/settings.json", ".mcp.json"]);
    assert_eq!(fx.written(), before);
}

#[test]
fn a_relative_hooks_folder_of_the_branch_asks_and_runs_nothing() {
    let (fx, _) = fixture(&[".githooks/post-index-change"]);
    git(&fx.repo, &["config", "core.hooksPath", "./.githooks"]);

    let ask = asked(fx.open(None));

    assert_eq!(ask.files, [".githooks/post-index-change"]);
    assert!(!fx.root.join("ran").exists());
}

#[test]
fn an_accepted_commit_opens_and_a_newer_one_asks_again() {
    let (fx, head) = fixture(&[".claude/settings.json"]);

    assert_eq!(asked(fx.open(Some(&"0".repeat(40)))).commit, head);
    assert!(matches!(fx.open(Some(&head)), PrBranchOpen::Opened(o) if o.created));
}

#[test]
fn a_branch_that_changes_no_launch_file_opens_without_asking() {
    let (fx, _) = fixture(&["src/a.sh", ".githooks/post-checkout"]);

    assert!(matches!(fx.open(None), PrBranchOpen::Opened(o) if o.created));
}
