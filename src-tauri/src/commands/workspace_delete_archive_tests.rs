use std::path::Path;
use std::sync::{Arc, Mutex};

use super::*;
use crate::ctl::fake_host::session_row;
use crate::db::Database;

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

struct Effects;

impl CleanupEffects for Effects {
    fn session_forgotten(&self) {}
    fn threads_deleted(&self, _ids: &[String]) {}
}

#[test]
fn delete_of_an_archived_workspace_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let repo = root.join("repo");
    std::fs::create_dir_all(&repo).unwrap();
    git(&repo, &["init", "-q", "-b", "main"]);
    git(&repo, &["commit", "-q", "--allow-empty", "-m", "init"]);
    let worktree = repo.join(".worktrees/a");
    git(
        &repo,
        &["worktree", "add", "-q", "-b", "nergal/a", ".worktrees/a"],
    );
    let db: SharedDb = Arc::new(Mutex::new(Database::open_in_memory().unwrap()));
    {
        let db = db.lock().unwrap();
        db.create_workspace("w1", "w1", &repo.to_string_lossy())
            .unwrap();
        let mut row = session_row("s1", "w1", "s1");
        row.worktree_path = Some(worktree.clone());
        row.worktree_branch = Some("nergal/a".into());
        db.create_session(&row).unwrap();
        db.set_workspace_archived("w1", true).unwrap();
    }
    let agents = AgentRuntimeState::bootstrap().unwrap();

    let result = gather(&db, "w1", &root.join("no-obsidian.toml")).and_then(|gathered| {
        let removed = remove(gathered, &[], &root.join("deleted-branches.log"));
        finish(&db, &agents, &Effects, removed)
    });

    let error = result.expect_err("the delete must be refused");
    assert_eq!(error.message, "Restore the workspace before you delete it.");
    assert!(worktree.is_dir());
    let db = db.lock().unwrap();
    assert!(db.find_session("s1").unwrap().is_some());
    assert!(db.workspace_repo_path("w1").unwrap().is_some());
}
