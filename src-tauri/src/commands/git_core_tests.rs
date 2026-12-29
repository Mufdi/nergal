use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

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

struct Repo {
    _dir: tempfile::TempDir,
    db: SharedDb,
    path: PathBuf,
}

fn repo_with_session(worktree_branch: Option<&str>) -> Repo {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().canonicalize().unwrap().join("repo");
    std::fs::create_dir_all(&path).unwrap();
    git(&path, &["init", "-q", "-b", "main"]);
    git(&path, &["config", "user.name", "nergal-test"]);
    git(&path, &["config", "user.email", "test@example.invalid"]);
    std::fs::write(path.join("a.txt"), "one\n").unwrap();
    git(&path, &["add", "a.txt"]);
    git(&path, &["commit", "-q", "-m", "init"]);
    let db: SharedDb = Arc::new(Mutex::new(Database::open_in_memory().unwrap()));
    {
        let db = db.lock().unwrap();
        db.create_workspace("W1", "W1", &path.to_string_lossy())
            .unwrap();
        let mut row = session_row("S1", "W1", "S1");
        if let Some(branch) = worktree_branch {
            git(&path, &["checkout", "-q", "-b", branch]);
            row.worktree_branch = Some(branch.to_string());
        }
        db.create_session(&row).unwrap();
    }
    Repo {
        _dir: dir,
        db,
        path,
    }
}

fn json<T: serde::Serialize>(value: &T) -> serde_json::Value {
    serde_json::to_value(value).unwrap()
}

#[test]
fn status_changed_files_and_diff_match_the_worktree_functions() {
    let repo = repo_with_session(None);
    std::fs::write(repo.path.join("a.txt"), "one\ntwo\n").unwrap();
    std::fs::write(repo.path.join("new.txt"), "n\n").unwrap();
    git(&repo.path, &["add", "a.txt"]);

    let status = git_status_core(&repo.db, "S1").unwrap();
    let changed = changed_files_core(&repo.db, "S1").unwrap();
    let diff = file_diff_core(&repo.db, "S1", "a.txt").unwrap();

    assert_eq!(
        json(&status)["staged"],
        json(&crate::worktree::staged_files(&repo.path).unwrap())
    );
    assert_eq!(
        json(&changed),
        json(&crate::worktree::changed_files(&repo.path).unwrap())
    );
    assert_eq!(
        diff.diff_text,
        crate::worktree::file_diff(&repo.path, "a.txt").unwrap()
    );
}

#[test]
fn the_diff_reads_a_path_with_brackets_as_written() {
    let repo = repo_with_session(None);
    let route = "app/[id]/page.tsx";
    for path in [route, "app/i/page.tsx"] {
        std::fs::create_dir_all(repo.path.join(path).parent().unwrap()).unwrap();
        std::fs::write(repo.path.join(path), "one\n").unwrap();
    }
    git(&repo.path, &["add", "."]);
    git(&repo.path, &["commit", "-m", "routes"]);
    for path in [route, "app/i/page.tsx"] {
        std::fs::write(repo.path.join(path), "two\n").unwrap();
    }

    let diff = file_diff_core(&repo.db, "S1", route).unwrap();

    assert_eq!(diff.diff_text.matches("diff --git").count(), 1);
    assert!(diff.diff_text.contains("a/app/[id]/page.tsx"));
}

#[test]
fn a_file_named_like_an_option_never_writes_another_file() {
    let repo = repo_with_session(None);
    let victim = repo.path.join("victim.txt");
    std::fs::write(&victim, "keep me\n").unwrap();
    std::fs::write(repo.path.join("--output=victim.txt"), "x\n").unwrap();

    let diff = file_diff_core(&repo.db, "S1", "--output=victim.txt").unwrap();

    assert_eq!(std::fs::read_to_string(&victim).unwrap(), "keep me\n");
    assert!(diff.diff_text.contains("+x"));
}

#[test]
fn stage_and_unstage_follow_the_selector() {
    let repo = repo_with_session(None);
    std::fs::write(repo.path.join("a.txt"), "changed\n").unwrap();
    std::fs::write(repo.path.join("b.txt"), "b\n").unwrap();

    stage_core(&repo.db, "S1", Some("a.txt"), false).unwrap();
    assert_eq!(
        git(&repo.path, &["diff", "--cached", "--name-only"]),
        "a.txt"
    );
    stage_core(&repo.db, "S1", None, true).unwrap();
    assert_eq!(
        git(&repo.path, &["diff", "--cached", "--name-only"]),
        "a.txt\nb.txt"
    );
    unstage_core(&repo.db, "S1", Some("b.txt"), false).unwrap();
    assert_eq!(
        git(&repo.path, &["diff", "--cached", "--name-only"]),
        "a.txt"
    );
    unstage_core(&repo.db, "S1", None, true).unwrap();
    assert_eq!(git(&repo.path, &["diff", "--cached", "--name-only"]), "");
}

#[test]
fn stage_with_both_or_neither_selector_returns_the_selector_error() {
    let repo = repo_with_session(None);
    std::fs::write(repo.path.join("a.txt"), "changed\n").unwrap();

    for (path, all) in [(Some("a.txt"), true), (None, false)] {
        let error = stage_core(&repo.db, "S1", path, all).unwrap_err();
        assert!(error.contains("exactly one"), "{error}");
        let error = unstage_core(&repo.db, "S1", path, all).unwrap_err();
        assert!(error.contains("exactly one"), "{error}");
    }
    assert_eq!(git(&repo.path, &["diff", "--cached", "--name-only"]), "");
}

#[test]
fn rename_the_branch_keeps_the_session_record() {
    let repo = repo_with_session(Some("nergal/one"));

    rename_branch_core(&repo.db, "S1", "nergal/renamed").unwrap();

    assert_eq!(
        git(&repo.path, &["branch", "--show-current"]),
        "nergal/renamed"
    );
    let stored = repo.db.lock().unwrap().find_session("S1").unwrap().unwrap();
    assert_eq!(stored.worktree_branch.as_deref(), Some("nergal/renamed"));
}

#[test]
fn rename_leaves_a_session_without_a_worktree_branch_alone() {
    let repo = repo_with_session(None);

    rename_branch_core(&repo.db, "S1", "trunk").unwrap();

    let stored = repo.db.lock().unwrap().find_session("S1").unwrap().unwrap();
    assert_eq!(stored.worktree_branch, None);
    assert_eq!(git(&repo.path, &["branch", "--show-current"]), "trunk");
}

#[test]
fn stash_cores_match_the_worktree_functions() {
    let repo = repo_with_session(None);
    std::fs::write(repo.path.join("a.txt"), "dirty\n").unwrap();

    stash_create_core(&repo.db, "S1", "wip").unwrap();
    let listed = stash_list_core(&repo.db, "S1").unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(
        json(&listed),
        json(&crate::worktree::stash_list(&repo.path).unwrap())
    );
    assert_eq!(
        stash_show_core(&repo.db, "S1", 0).unwrap(),
        crate::worktree::stash_show(&repo.path, 0).unwrap()
    );

    let applied = stash_apply_core(&repo.db, "S1", 0).unwrap();
    assert!(applied.conflicted_files.is_empty() && applied.stash_kept);
    git(&repo.path, &["checkout", "--", "a.txt"]);
    stash_pop_core(&repo.db, "S1", 0).unwrap();
    assert!(stash_list_core(&repo.db, "S1").unwrap().is_empty());

    stash_create_core(&repo.db, "S1", "again").unwrap();
    stash_drop_core(&repo.db, "S1", 0).unwrap();
    assert!(stash_list_core(&repo.db, "S1").unwrap().is_empty());

    std::fs::write(repo.path.join("a.txt"), "third\n").unwrap();
    stash_create_core(&repo.db, "S1", "third").unwrap();
    stash_branch_core(&repo.db, "S1", 0, "from-stash").unwrap();
    assert_eq!(git(&repo.path, &["branch", "--show-current"]), "from-stash");
}

#[test]
fn pull_target_and_branches_match_the_worktree_functions() {
    let repo = repo_with_session(None);
    git(&repo.path, &["checkout", "-q", "-b", "feature"]);
    std::fs::write(repo.path.join("f.txt"), "f\n").unwrap();
    git(&repo.path, &["add", "f.txt"]);
    git(&repo.path, &["commit", "-q", "-m", "feature"]);
    git(&repo.path, &["checkout", "-q", "main"]);

    let branches = branches_core(&repo.db, "W1").unwrap();
    assert_eq!(
        branches,
        crate::worktree::list_branches(&repo.path).unwrap()
    );

    let conflicts = pull_target_core(&repo.db, "S1", "feature").unwrap();
    assert!(conflicts.is_empty());
    assert!(repo.path.join("f.txt").exists());
}
