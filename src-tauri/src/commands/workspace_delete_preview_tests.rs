use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use super::*;
use crate::ctl::fake_host::session_row;
use crate::db::Database;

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

fn commit_file(dir: &Path, name: &str) -> String {
    std::fs::write(dir.join(name), "x\n").unwrap();
    git(dir, &["add", name]);
    git(dir, &["commit", "-q", "-m", name]);
    git(dir, &["rev-parse", "HEAD"])
}

struct Fixture {
    _dir: tempfile::TempDir,
    root: PathBuf,
    /// The path the workspace is stored with.
    repo: PathBuf,
    db: SharedDb,
}

fn fixture(through_symlink: bool) -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let real = root.join("repo");
    std::fs::create_dir_all(&real).unwrap();
    git(&real, &["init", "-q", "-b", "main"]);
    commit_file(&real, "a.txt");
    std::fs::write(real.join(".git/info/exclude"), ".worktrees/\n").unwrap();
    let repo = if through_symlink {
        let link = root.join("link");
        #[cfg(unix)]
        std::os::unix::fs::symlink(&real, &link).unwrap();
        link
    } else {
        real
    };
    let db: SharedDb = Arc::new(Mutex::new(Database::open_in_memory().unwrap()));
    db.lock()
        .unwrap()
        .create_workspace("W", "W", &repo.to_string_lossy())
        .unwrap();
    Fixture {
        _dir: dir,
        root,
        repo,
        db,
    }
}

fn add_session(fx: &Fixture, name: &str) -> PathBuf {
    let worktree = fx.repo.join(".worktrees").join(name);
    let branch = format!("nergal/{name}");
    git(
        &fx.repo,
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            &branch,
            &worktree.to_string_lossy(),
        ],
    );
    let mut row = session_row(&format!("S-{name}"), "W", name);
    row.worktree_path = Some(worktree.clone());
    row.worktree_branch = Some(branch);
    fx.db.lock().unwrap().create_session(&row).unwrap();
    worktree
}

fn publish(fx: &Fixture, name: &str) {
    let branch = format!("nergal/{name}");
    let remote = format!("refs/remotes/origin/{branch}");
    git(&fx.repo, &["update-ref", &remote, &branch]);
}

#[test]
fn the_dialog_names_worktrees_and_branches() {
    let fx = fixture(false);
    let docs = add_session(&fx, "docs");
    commit_file(&docs, "local.txt");
    std::fs::write(docs.join("new.txt"), "new\n").unwrap();
    add_session(&fx, "api");
    publish(&fx, "api");
    let ui = add_session(&fx, "ui");
    commit_file(&ui, "ui.txt");

    let preview = preview(&fx.db, "W").unwrap();

    assert_eq!(
        preview.at_risk,
        vec![AtRisk {
            session_id: "S-docs".to_string(),
            session_name: "docs".to_string(),
            folder: "docs".to_string(),
            reason: "uncommitted",
        }]
    );
    assert_eq!(preview.branches, vec!["nergal/api".to_string()]);
    assert!(
        fx.root.join("repo/.worktrees/api").exists(),
        "a preview removes nothing"
    );
}

#[cfg(unix)]
#[test]
fn the_dialog_lists_a_branch_behind_a_symlinked_repository_path() {
    let fx = fixture(true);
    add_session(&fx, "api");
    publish(&fx, "api");

    let preview = preview(&fx.db, "W").unwrap();

    assert_eq!(preview.branches, vec!["nergal/api".to_string()]);
}

#[test]
fn the_dialog_lists_a_branch_whose_folder_is_gone() {
    let fx = fixture(false);
    let api = add_session(&fx, "api");
    publish(&fx, "api");
    std::fs::remove_dir_all(&api).unwrap();

    let preview = preview(&fx.db, "W").unwrap();

    assert_eq!(preview.branches, vec!["nergal/api".to_string()]);
    assert_eq!(preview.at_risk, Vec::new());
}

#[cfg(unix)]
#[test]
fn a_gone_folder_behind_a_symlinked_repository_path_still_lists_its_branch() {
    let fx = fixture(true);
    let api = add_session(&fx, "api");
    publish(&fx, "api");
    std::fs::remove_dir_all(&api).unwrap();

    let preview = preview(&fx.db, "W").unwrap();

    assert_eq!(preview.branches, vec!["nergal/api".to_string()]);
}
