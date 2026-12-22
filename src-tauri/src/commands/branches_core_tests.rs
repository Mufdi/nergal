use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::*;
use crate::ctl::fake_host::session_row;
use crate::db::{Database, SharedDb};

fn git(dir: &Path, args: &[&str]) -> String {
    let out = std::process::Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}");
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

struct Fixture {
    _dir: tempfile::TempDir,
    db: SharedDb,
    repo: PathBuf,
    record: PathBuf,
}

fn fixture(branches: &[&str]) -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let repo = root.join("repo");
    std::fs::create_dir_all(&repo).unwrap();
    git(&repo, &["init", "-q", "-b", "main"]);
    std::fs::write(repo.join("a.txt"), "a\n").unwrap();
    git(&repo, &["add", "a.txt"]);
    git(&repo, &["commit", "-q", "-m", "init"]);
    for branch in branches {
        git(&repo, &["branch", branch]);
    }
    let db: SharedDb = Arc::new(Mutex::new(Database::open_in_memory().unwrap()));
    db.lock()
        .unwrap()
        .create_workspace("WORKSPACE1", "w", &repo.to_string_lossy())
        .unwrap();
    Fixture {
        record: root.join("deleted.log"),
        _dir: dir,
        db,
        repo,
    }
}

#[test]
fn same_second_opens_do_not_collide() {
    let fx = fixture(&["nergal/a-1", "nergal/b-1"]);

    let first = open_branch_session_core(&fx.db, "WORKSPACE1", "nergal/a-1", 1_700_000_000, vec![])
        .unwrap()
        .0;
    let second =
        open_branch_session_core(&fx.db, "WORKSPACE1", "nergal/b-1", 1_700_000_000, vec![])
            .unwrap()
            .0;

    assert_ne!(first.id, second.id);
    let db = fx.db.lock().unwrap();
    let stored_first = db.find_session(&first.id).unwrap().unwrap();
    let stored_second = db.find_session(&second.id).unwrap().unwrap();
    assert_eq!(stored_first.worktree_branch.as_deref(), Some("nergal/a-1"));
    assert_eq!(stored_second.worktree_branch.as_deref(), Some("nergal/b-1"));
}

#[test]
fn two_opens_in_one_second_get_distinct_sessions() {
    let fx = fixture(&["nergal/a", "nergal/b"]);

    let first = open_branch_session_core(&fx.db, "WORKSPACE1", "nergal/a", 1_700_000_000, vec![])
        .unwrap()
        .0;
    let second = open_branch_session_core(&fx.db, "WORKSPACE1", "nergal/b", 1_700_000_000, vec![])
        .unwrap()
        .0;

    assert_ne!(first.id, second.id);
    let db = fx.db.lock().unwrap();
    assert!(db.find_session(&first.id).unwrap().is_some());
    assert!(db.find_session(&second.id).unwrap().is_some());
}

#[test]
fn open_and_delete_serialize_on_the_repository_lock() {
    let fx = fixture(&["nergal/c"]);
    let sha = git(&fx.repo, &["rev-parse", "nergal/c"]);
    let lock = branch_repo_lock(&fx.repo);
    let held = lock.lock().unwrap();
    let (probe_tx, probe_rx) = mpsc::channel();
    let (db, repo, record) = (fx.db.clone(), fx.repo.clone(), fx.record.clone());
    let worker = std::thread::spawn(move || {
        delete_local_branch_core_with(&db, "WORKSPACE1", "nergal/c", &sha, &record, &|| {
            let _ = probe_tx.send(());
        })
    });
    probe_rx
        .recv_timeout(Duration::from_secs(5))
        .expect("the delete never reached its lock probe");

    assert!(
        fx.db.try_lock().is_ok(),
        "the database lock is free while the delete waits for the repository lock"
    );
    let mut owner = session_row("S-owner", "WORKSPACE1", "owner");
    owner.worktree_branch = Some("nergal/c".to_string());
    fx.db.lock().unwrap().create_session(&owner).unwrap();
    drop(held);

    let outcome = worker.join().unwrap().unwrap();

    match outcome {
        LocalBranchDelete::Kept { message } => assert!(message.contains("owner"), "{message}"),
        other => panic!("expected the branch to be kept, got {other:?}"),
    }
    assert_eq!(git(&repo, &["branch", "--list", "nergal/c"]), "nergal/c");
}
