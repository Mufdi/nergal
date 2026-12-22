use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use super::*;
use crate::ctl::fake_host::session_row;
use crate::db::{Database, SharedDb};
use crate::worktree::{GhBin, ShipStage};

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

const PR_JSON: &str = r#"{"number":7,"title":"t","state":"OPEN","url":"https://example.invalid/o/r/pull/7","mergeable":"MERGEABLE"}"#;

struct Fixture {
    dir: tempfile::TempDir,
    db: SharedDb,
    repo: PathBuf,
    log: PathBuf,
}

fn fixture(base: &str, worktree_branch: Option<&str>) -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let repo = root.join("repo");
    let remote = root.join("remote.git");
    std::fs::create_dir_all(&repo).unwrap();
    std::fs::create_dir_all(&remote).unwrap();
    git(&remote, &["init", "-q", "--bare", "-b", base]);
    git(&repo, &["init", "-q", "-b", base]);
    git(&repo, &["config", "user.name", "nergal-test"]);
    git(&repo, &["config", "user.email", "test@example.invalid"]);
    std::fs::write(repo.join("a.txt"), "one\n").unwrap();
    git(&repo, &["add", "a.txt"]);
    git(&repo, &["commit", "-q", "-m", "init"]);
    git(
        &repo,
        &["remote", "add", "origin", &remote.to_string_lossy()],
    );
    git(&repo, &["push", "-q", "origin", base]);
    let db: SharedDb = Arc::new(Mutex::new(Database::open_in_memory().unwrap()));
    {
        let db = db.lock().unwrap();
        db.create_workspace("W1", "W1", &repo.to_string_lossy())
            .unwrap();
        let mut row = session_row("S1", "W1", "S1");
        if let Some(branch) = worktree_branch {
            git(&repo, &["checkout", "-q", "-b", branch]);
            row.worktree_branch = Some(branch.to_string());
        }
        db.create_session(&row).unwrap();
    }
    Fixture {
        log: root.join("gh.log"),
        dir,
        db,
        repo,
    }
}

impl Fixture {
    fn gh(&self, extra: &str) -> GhBin {
        let path = self.dir.path().join("gh");
        let script = format!(
            "#!/bin/sh\necho \"$@\" >> '{}'\n{extra}\ncase \"$1 $2\" in\n  \"pr create\") echo https://example.invalid/o/r/pull/7 ;;\n  \"pr merge\") exit 0 ;;\n  \"auth status\") exit 0 ;;\n  *) echo '{PR_JSON}' ;;\nesac\n",
            self.log.display()
        );
        std::fs::write(&path, script).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        GhBin::new(path)
    }

    fn gh_calls(&self) -> String {
        std::fs::read_to_string(&self.log).unwrap_or_default()
    }

    fn commit_change(&self) {
        std::fs::write(self.repo.join("b.txt"), "two\n").unwrap();
        git(&self.repo, &["add", "b.txt"]);
    }
}

#[test]
fn ctl_and_dialog_resolve_the_same_base_branch() {
    let fx = fixture("master", Some("nergal/x"));
    fx.commit_change();
    git(&fx.repo, &["add", "b.txt"]);
    git(&fx.repo, &["commit", "-q", "-m", "change"]);
    git(&fx.repo, &["push", "-q", "-u", "origin", "nergal/x"]);

    create_pr_core(&fx.db, "S1", "title", "body", &fx.gh("")).unwrap();

    let calls = fx.gh_calls();
    assert!(calls.contains("--base master"), "{calls}");
}

#[test]
fn create_a_pr_without_a_worktree_branch() {
    let fx = fixture("main", None);

    let err = create_pr_core(&fx.db, "S1", "title", "body", &fx.gh(""))
        .err()
        .unwrap();

    assert!(err.contains("session has no worktree branch"), "{err}");
    assert_eq!(fx.gh_calls(), "");
}

#[test]
fn auto_merge_stage() {
    let fx = fixture("main", Some("nergal/x"));
    fx.commit_change();
    let order = Mutex::new(Vec::new());

    git_ship_core(
        &fx.db,
        "S1",
        &ShipArgs {
            message: Some("ship it"),
            pr_title: "title",
            pr_body: "body",
            auto_merge: true,
            target_branch: None,
        },
        &fx.gh(""),
        &|stage, ok| order.lock().unwrap().push(format!("{stage:?}:{ok}")),
        &|ok| order.lock().unwrap().push(format!("auto:{ok}")),
    )
    .unwrap();

    let seen = order.lock().unwrap().clone();
    assert_eq!(
        seen.last().map(String::as_str),
        Some("auto:true"),
        "{seen:?}"
    );
    let stages: Vec<_> = seen.iter().filter(|s| !s.starts_with("auto")).collect();
    assert_eq!(
        stages,
        [
            &format!("{:?}:true", ShipStage::Commit),
            &format!("{:?}:true", ShipStage::Push),
            &format!("{:?}:true", ShipStage::Pr)
        ]
    );
}

#[test]
fn target_branch_override_in_ship() {
    let fx = fixture("main", Some("nergal/x"));
    fx.commit_change();

    git_ship_core(
        &fx.db,
        "S1",
        &ShipArgs {
            message: Some("ship it"),
            pr_title: "title",
            pr_body: "body",
            auto_merge: false,
            target_branch: Some("develop"),
        },
        &fx.gh(""),
        &|_, _| {},
        &|_| {},
    )
    .unwrap();

    assert!(
        fx.gh_calls().contains("--base develop"),
        "{}",
        fx.gh_calls()
    );
}

#[test]
fn the_executor_passes_the_core_s_failure_through() {
    let fx = fixture("main", Some("nergal/x"));
    fx.commit_change();
    git(
        &fx.repo,
        &["remote", "set-url", "origin", "/nonexistent/remote.git"],
    );

    let err = git_ship_core(
        &fx.db,
        "S1",
        &ShipArgs {
            message: Some("ship it"),
            pr_title: "title",
            pr_body: "body",
            auto_merge: false,
            target_branch: None,
        },
        &fx.gh(""),
        &|_, _| {},
        &|_| {},
    )
    .err()
    .unwrap();

    assert!(err.contains("git push failed:"), "{err}");
}

#[test]
fn merge_with_an_unknown_strategy() {
    let fx = fixture("main", None);

    let err = gh_pr_merge_core(&fx.db, "W1", 7, Some("fast"), &fx.gh(""))
        .err()
        .unwrap();

    assert!(err.contains("fast"), "{err}");
    assert!(!fx.gh_calls().contains("pr merge"), "{}", fx.gh_calls());
}

#[test]
fn merge_blocked_by_a_conflict() {
    let fx = fixture("main", None);
    let gh = fx.gh(r#"if [ "$1 $2" = "pr view" ]; then echo '{"number":7,"title":"t","state":"OPEN","url":"u","mergeable":"CONFLICTING"}'; exit 0; fi"#);

    let err = gh_pr_merge_core(&fx.db, "W1", 7, Some("squash"), &gh).unwrap_err();

    assert!(err.contains("mergeable=false"), "{err}");
    assert!(!fx.gh_calls().contains("pr merge"), "{}", fx.gh_calls());
}

#[test]
fn pr_diff_core_returns_the_gh_output() {
    let fx = fixture("main", None);
    let gh = fx.gh(r#"if [ "$1 $2" = "pr diff" ]; then echo 'diff --git a/x b/x'; exit 0; fi"#);

    let diff = pr_diff_core(&fx.db, "W1", 7, &gh).unwrap();

    assert!(diff.contains("diff --git"), "{diff}");
}
