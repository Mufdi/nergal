use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use super::*;
use crate::ctl::fake_host::session_row;
use crate::db::{Database, SharedDb};

fn git(dir: &Path, args: &[&str]) -> std::process::Output {
    std::process::Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap()
}

fn git_ok(dir: &Path, args: &[&str]) -> String {
    let out = git(dir, args);
    assert!(out.status.success(), "git {args:?}");
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

struct Fixture {
    _dir: tempfile::TempDir,
    db: SharedDb,
    repo: PathBuf,
}

fn conflicted() -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let repo = dir.path().canonicalize().unwrap().join("repo");
    std::fs::create_dir_all(&repo).unwrap();
    git_ok(&repo, &["init", "-q", "-b", "main"]);
    for name in ["a.txt", "b.txt"] {
        std::fs::write(repo.join(name), "base\n").unwrap();
    }
    git_ok(&repo, &["add", "."]);
    git_ok(&repo, &["commit", "-q", "-m", "base"]);
    git_ok(&repo, &["checkout", "-q", "-b", "other"]);
    for name in ["a.txt", "b.txt"] {
        std::fs::write(repo.join(name), "theirs\n").unwrap();
    }
    git_ok(&repo, &["commit", "-q", "-am", "theirs"]);
    git_ok(&repo, &["checkout", "-q", "main"]);
    for name in ["a.txt", "b.txt"] {
        std::fs::write(repo.join(name), "ours\n").unwrap();
    }
    git_ok(&repo, &["commit", "-q", "-am", "ours"]);
    assert!(!git(&repo, &["merge", "other"]).status.success());
    let db: SharedDb = Arc::new(Mutex::new(Database::open_in_memory().unwrap()));
    {
        let db = db.lock().unwrap();
        db.create_workspace("W1", "W1", &repo.to_string_lossy())
            .unwrap();
        db.create_session(&session_row("S1", "W1", "S1")).unwrap();
    }
    Fixture {
        _dir: dir,
        db,
        repo,
    }
}

#[test]
fn resolve_one_conflicted_file() {
    let fx = conflicted();

    let remaining = conflict_resolve_core(&fx.db, "S1", "./a.txt", "merged\n").unwrap();

    assert_eq!(remaining, ["b.txt"]);
    assert_eq!(
        std::fs::read_to_string(fx.repo.join("a.txt")).unwrap(),
        "merged\n"
    );
    assert_eq!(
        git_ok(&fx.repo, &["diff", "--name-only", "--diff-filter=U"]),
        "b.txt"
    );
}

#[test]
fn versions_of_a_conflicted_file() {
    let fx = conflicted();

    let versions = conflict_versions_core(&fx.db, "S1", "a.txt").unwrap();

    assert_eq!(versions.ours, "ours\n");
    assert_eq!(versions.theirs, "theirs\n");
    assert!(versions.merged.contains("<<<<<<<"), "{}", versions.merged);
}
