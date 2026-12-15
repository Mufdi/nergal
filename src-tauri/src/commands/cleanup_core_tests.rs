use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use super::*;
use crate::agents::state::AgentRuntimeState;
use crate::ctl::fake_host::session_row;
use crate::db::{Database, SharedDb};

fn git(dir: &Path, args: &[&str]) -> String {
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
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

#[derive(Default)]
struct Recorder {
    forgotten: Mutex<u32>,
    threads: Mutex<Vec<Vec<String>>>,
}

impl CleanupEffects for Recorder {
    fn session_forgotten(&self) {
        *self.forgotten.lock().unwrap() += 1;
    }

    fn threads_deleted(&self, ids: &[String]) {
        self.threads.lock().unwrap().push(ids.to_vec());
    }
}

struct Fixture {
    _dir: tempfile::TempDir,
    db: SharedDb,
    agents: AgentRuntimeState,
    repo: PathBuf,
    worktree: PathBuf,
}

fn fixture() -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let repo = root.join("repo");
    std::fs::create_dir_all(&repo).unwrap();
    git(&repo, &["init", "-q", "-b", "main"]);
    std::fs::write(repo.join("a.txt"), "one\n").unwrap();
    git(&repo, &["add", "a.txt"]);
    git(&repo, &["commit", "-q", "-m", "init"]);
    let worktree = root.join("wt");
    git(
        &repo,
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            "nergal/x",
            &worktree.to_string_lossy(),
        ],
    );
    let db: SharedDb = Arc::new(Mutex::new(Database::open_in_memory().unwrap()));
    {
        let db = db.lock().unwrap();
        db.create_workspace("W1", "W1", &repo.to_string_lossy())
            .unwrap();
        db.create_session(&session_row("S0", "W1", "root")).unwrap();
        let mut row = session_row("S1", "W1", "S1");
        row.worktree_path = Some(worktree.clone());
        row.worktree_branch = Some("nergal/x".to_string());
        db.create_session(&row).unwrap();
    }
    Fixture {
        _dir: dir,
        db,
        agents: AgentRuntimeState::bootstrap().unwrap(),
        repo,
        worktree,
    }
}

#[test]
fn cleanup_removes_worktree_branch_and_row_and_reports_effects() {
    let fx = fixture();
    let effects = Recorder::default();

    let result = cleanup_merged_session_core(&fx.db, &fx.agents, &effects, "S1").unwrap();

    assert!(result.deleted);
    assert!(!fx.worktree.exists());
    assert_eq!(git(&fx.repo, &["branch", "--list", "nergal/x"]), "");
    assert!(fx.db.lock().unwrap().find_session("S1").unwrap().is_none());
    assert_eq!(*effects.forgotten.lock().unwrap(), 1);
    assert_eq!(effects.threads.lock().unwrap().len(), 1);
}

#[test]
fn last_root_session_is_refused() {
    let fx = fixture();
    fx.db.lock().unwrap().delete_session("S0").unwrap();
    let effects = Recorder::default();

    let err = cleanup_merged_session_core(&fx.db, &fx.agents, &effects, "S1")
        .err()
        .unwrap();

    assert_eq!(err, LAST_ROOT_SESSION_ERROR);
    assert!(fx.worktree.exists());
    assert!(fx.db.lock().unwrap().find_session("S1").unwrap().is_some());
    assert_eq!(*effects.forgotten.lock().unwrap(), 0);
}

#[test]
fn worktree_removal_fails() {
    let fx = fixture();
    std::fs::write(fx.worktree.join("keep.txt"), "x\n").unwrap();
    git(&fx.worktree, &["add", "keep.txt"]);
    git(
        &fx.repo,
        &["worktree", "lock", &fx.worktree.to_string_lossy()],
    );
    let effects = Recorder::default();

    let result = cleanup_merged_session_core(&fx.db, &fx.agents, &effects, "S1");

    assert!(result.is_err());
    assert!(fx.db.lock().unwrap().find_session("S1").unwrap().is_some());
    assert_eq!(*effects.forgotten.lock().unwrap(), 0);
}

#[test]
fn the_preview_reports_what_is_lost() {
    let fx = fixture();
    for n in 0..3 {
        std::fs::write(fx.worktree.join(format!("c{n}.txt")), "c\n").unwrap();
        git(&fx.worktree, &["add", "."]);
        git(&fx.worktree, &["commit", "-q", "-m", &format!("c{n}")]);
    }
    std::fs::write(fx.worktree.join("dirty.txt"), "d\n").unwrap();

    let preview = cleanup_preview_core(&fx.db, "S1").unwrap();

    assert_eq!(preview.branch.as_deref(), Some("nergal/x"));
    assert_eq!(preview.target, "main");
    assert_eq!(preview.commits_not_in_target, 3);
    assert!(preview.dirty);
}

#[test]
fn a_clean_merged_worktree_previews_nothing_lost() {
    let fx = fixture();

    let preview = cleanup_preview_core(&fx.db, "S1").unwrap();

    assert_eq!(preview.commits_not_in_target, 0);
    assert!(!preview.dirty);
}
