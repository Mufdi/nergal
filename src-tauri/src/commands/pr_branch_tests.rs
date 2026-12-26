use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::*;
use crate::agents::state::AgentRuntimeState;
use crate::commands::git::get_session_git_info_blocking;
use crate::commands::workspace_delete;
use crate::commands::workspaces_sessions::{
    CleanupEffects, cleanup_merged_session_core, notices_after_removal,
};
use crate::ctl::fake_host::session_row;
use crate::db::{Database, SharedDb};
use crate::worktree::{BranchOutcome, GhBin, delete_branch, drop_session_branch, remove_worktree};

const WS: &str = "WORKSPACE1";
const KEPT: &str = "Branch feat/login kept: Nergal did not create it";

fn git_command(dir: &Path, args: &[&str]) -> std::process::Output {
    Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
        .args(args)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .current_dir(dir)
        .output()
        .unwrap()
}

fn git(dir: &Path, args: &[&str]) -> String {
    let out = git_command(dir, args);
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn script(path: &Path, body: &str) {
    std::fs::write(path, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

struct Fixture {
    _dir: tempfile::TempDir,
    root: PathBuf,
    repo: PathBuf,
    db: SharedDb,
}

fn fixture() -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let repo = root.join("repo");
    std::fs::create_dir_all(&repo).unwrap();
    git(&root, &["init", "-q", "--bare", "-b", "main", "origin.git"]);
    git(&repo, &["init", "-q", "-b", "main"]);
    std::fs::write(repo.join(".gitignore"), ".worktrees/\n").unwrap();
    std::fs::write(repo.join("a.txt"), "a\n").unwrap();
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "-q", "-m", "init"]);
    git(
        &repo,
        &["remote", "add", "origin", &text(&root.join("origin.git"))],
    );
    git(&repo, &["push", "-q", "origin", "main"]);
    script(
        &root.join("gh"),
        &format!(
            "[ \"$1 $2\" = \"pr view\" ] || {{ echo \"unexpected: $*\" >&2; exit 64; }}\ncat \"{}/pr-$3.json\"",
            text(&root)
        ),
    );
    let db: SharedDb = Arc::new(Mutex::new(Database::open_in_memory().unwrap()));
    db.lock()
        .unwrap()
        .create_workspace(WS, "w", &text(&repo))
        .unwrap();
    Fixture {
        _dir: dir,
        root,
        repo,
        db,
    }
}

impl Fixture {
    fn git(&self, args: &[&str]) -> String {
        git(&self.repo, args)
    }

    /// A new commit on top of `parent` that moves no ref and no file.
    fn commit_on(&self, parent: &str, message: &str) -> String {
        let tree = format!("{parent}^{{tree}}");
        self.git(&["commit-tree", &tree, "-p", parent, "-m", message])
    }

    fn set_origin(&self, branch: &str, sha: &str) {
        let refspec = format!("{sha}:refs/heads/{branch}");
        self.git(&["push", "-q", "-f", "origin", &refspec]);
        let tracking = format!("refs/remotes/origin/{branch}");
        self.git(&["update-ref", "-d", &tracking]);
    }

    /// `branch` on origin only; returns its commit.
    fn remote_only(&self, branch: &str) -> String {
        let sha = self.commit_on("main", "C2");
        self.set_origin(branch, &sha);
        sha
    }

    fn pr(&self, number: u32, branch: &str, head: &str) {
        self.pr_with(number, branch, head, false, "OPEN");
    }

    fn pr_with(&self, number: u32, branch: &str, head: &str, fork: bool, state: &str) {
        let data = serde_json::json!({
            "headRefName": branch,
            "headRefOid": head,
            "isCrossRepository": fork,
            "state": state,
        });
        std::fs::write(
            self.root.join(format!("pr-{number}.json")),
            data.to_string(),
        )
        .unwrap();
    }

    fn open(&self, number: u32) -> Result<PrBranchSession, String> {
        self.open_as(number, None)
    }

    fn open_as(&self, number: u32, active: Option<&str>) -> Result<PrBranchSession, String> {
        open(&self.db, &self.root.join("gh"), number, active)
    }

    fn session(&self, id: &str, worktree: Option<&Path>, branch: Option<&str>, updated_at: u64) {
        let mut row = session_row(id, WS, id);
        row.worktree_path = worktree.map(Path::to_path_buf);
        row.worktree_branch = branch.map(str::to_string);
        row.updated_at = updated_at;
        self.db.lock().unwrap().create_session(&row).unwrap();
    }

    fn session_ids(&self) -> Vec<String> {
        let mut ids: Vec<String> = self
            .db
            .lock()
            .unwrap()
            .get_workspaces()
            .unwrap()
            .into_iter()
            .flat_map(|w| w.sessions)
            .map(|s| s.id)
            .collect();
        ids.sort();
        ids
    }

    fn add_worktree(&self, path: &Path, branch: &str) {
        self.git(&["worktree", "add", "-q", &text(path), branch]);
    }

    fn nergal_dir(&self, name: &str) -> PathBuf {
        self.repo.join(".worktrees").join("nergal").join(name)
    }

    fn sha_of(&self, branch: &str) -> String {
        self.git(&["rev-parse", &format!("refs/heads/{branch}")])
    }

    fn has_branch(&self, branch: &str) -> bool {
        let full = format!("refs/heads/{branch}");
        git_command(&self.repo, &["show-ref", "--verify", "--quiet", &full])
            .status
            .success()
    }

    fn upstream(&self, branch: &str) -> String {
        let key = format!("branch.{branch}.merge");
        let remote = format!("branch.{branch}.remote");
        let read = |k: &str| {
            let out = git_command(&self.repo, &["config", "--get", k]);
            String::from_utf8_lossy(&out.stdout).trim().to_string()
        };
        format!("{} {}", read(&remote), read(&key))
    }

    fn worktrees(&self) -> usize {
        self.git(&["worktree", "list", "--porcelain"])
            .lines()
            .filter(|l| l.starts_with("worktree "))
            .count()
    }

    /// Everything a refused open must leave alone.
    fn state(&self) -> (String, String, String, Vec<String>) {
        (
            self.git(&["for-each-ref", "refs/heads"]),
            self.git(&["config", "--local", "--list"]),
            self.git(&["worktree", "list", "--porcelain"]),
            self.session_ids(),
        )
    }

    /// Runs `before` on the origin side of every fetch.
    fn on_fetch(&self, before: &str) {
        let command = format!("{before}; git-upload-pack");
        self.git(&["config", "remote.origin.uploadpack", &command]);
    }

    fn count_fetches(&self) -> PathBuf {
        let marker = self.root.join("fetched");
        self.on_fetch(&format!("echo x >> '{}'", text(&marker)));
        marker
    }

    fn failing_checkout_hook(&self) {
        let hooks = self.root.join("hooks");
        std::fs::create_dir_all(&hooks).unwrap();
        script(&hooks.join("post-checkout"), "exit 1");
        self.git(&["config", "core.hooksPath", &text(&hooks)]);
    }

    /// A worktree on `branch` stopped in the middle of a conflicting rebase.
    fn mid_rebase(&self, path: &Path, branch: &str) -> String {
        self.git(&["worktree", "add", "-q", "-b", branch, &text(path), "main"]);
        std::fs::write(path.join("a.txt"), "branch\n").unwrap();
        git(path, &["commit", "-q", "-am", "branch change"]);
        std::fs::write(self.repo.join("a.txt"), "main\n").unwrap();
        self.git(&["commit", "-q", "-am", "main change"]);
        let sha = self.sha_of(branch);
        let refspec = format!("{sha}:refs/heads/{branch}");
        self.git(&["push", "-q", "origin", &refspec]);
        assert!(!git_command(path, &["rebase", "main"]).status.success());
        sha
    }
}

fn open(
    db: &SharedDb,
    gh: &Path,
    number: u32,
    active: Option<&str>,
) -> Result<PrBranchSession, String> {
    let gh = GhBin::new(gh).with_deadline(Instant::now() + Duration::from_secs(30));
    open_pr_branch_session_core(
        db,
        &gh,
        OpenPrBranch {
            workspace_id: WS,
            pr_number: number,
            active_session_id: active,
            accepted_commit: None,
            fetch_limit: Duration::from_secs(60),
            ts: 1_700_000_000,
            agent_capabilities: vec![],
        },
    )
    .map(|(outcome, _)| match outcome {
        PrBranchOpen::Opened(opened) => *opened,
        PrBranchOpen::NeedsConfirmation(ask) => panic!("asked for a confirmation: {ask:?}"),
    })
}

fn gone_message(name: &str, branch: &str) -> String {
    format!(
        "Session {name} was opened on {branch}, but its worktree folder is gone. Delete the session, then try again."
    )
}

#[test]
fn a_branch_that_exists_only_on_the_remote_is_fetched() {
    let fx = fixture();
    let c2 = fx.remote_only("nergal/toast");
    fx.pr(12, "nergal/toast", &c2);

    let opened = fx.open(12).unwrap();

    assert!(opened.created);
    assert_eq!(opened.session.name, "toast");
    assert_eq!(fx.sha_of("nergal/toast"), c2);
    assert_eq!(
        fx.upstream("nergal/toast"),
        "origin refs/heads/nergal/toast"
    );
    assert_eq!(
        git(&fx.nergal_dir("toast"), &["branch", "--show-current"]),
        "nergal/toast"
    );
    assert_eq!(fx.session_ids(), vec![opened.session.id]);
}

#[test]
fn a_branch_outside_the_nergal_prefix_gets_a_numbered_folder() {
    let fx = fixture();
    let c2 = fx.remote_only("feat/login");
    fx.pr(12, "feat/login", &c2);

    let opened = fx.open(12).unwrap();

    assert_eq!(opened.session.name, "pr-12");
    assert_eq!(opened.session.agent_id, "claude-code");
    assert_eq!(opened.session.worktree_path, Some(fx.nergal_dir("pr-12")));
    assert_eq!(
        git(&fx.nergal_dir("pr-12"), &["branch", "--show-current"]),
        "feat/login"
    );
}

#[test]
fn two_open_requests_make_one_session() {
    let fx = fixture();
    let c2 = fx.remote_only("feat/login");
    fx.pr(12, "feat/login", &c2);
    fx.on_fetch("sleep 0.5");

    let requests: Vec<_> = (0..2)
        .map(|_| {
            let (db, gh) = (fx.db.clone(), fx.root.join("gh"));
            std::thread::spawn(move || open(&db, &gh, 12, None))
        })
        .collect();
    let opened: Vec<PrBranchSession> = requests
        .into_iter()
        .map(|r| r.join().unwrap().unwrap())
        .collect();

    assert_eq!(opened[0].session.id, opened[1].session.id);
    assert_eq!(opened.iter().filter(|o| o.created).count(), 1);
    assert_eq!(fx.worktrees(), 2);
    assert_eq!(fx.session_ids().len(), 1);
}

#[test]
fn a_local_branch_behind_the_remote_is_fast_forwarded() {
    let fx = fixture();
    let c1 = fx.commit_on("main", "C1");
    let c2 = fx.commit_on(&c1, "C2");
    fx.git(&["branch", "feat/login", &c1]);
    fx.set_origin("feat/login", &c2);
    fx.pr(12, "feat/login", &c2);

    fx.open(12).unwrap();

    assert_eq!(fx.sha_of("feat/login"), c2);
    assert_eq!(fx.upstream("feat/login"), "origin refs/heads/feat/login");
}

#[test]
fn a_local_branch_ahead_of_the_remote_is_kept() {
    let fx = fixture();
    let c2 = fx.commit_on("main", "C2");
    let c3 = fx.commit_on(&c2, "C3");
    fx.git(&["branch", "feat/login", &c3]);
    fx.set_origin("feat/login", &c2);
    fx.pr(12, "feat/login", &c2);

    let opened = fx.open(12).unwrap();

    let worktree = opened.session.worktree_path.unwrap();
    assert_eq!(git(&worktree, &["rev-parse", "HEAD"]), c3);
    remove_worktree(&fx.repo, &worktree).unwrap();
    let refused = delete_branch(&fx.repo, "feat/login").unwrap_err();
    assert!(refused.to_string().contains(KEPT), "{refused}");
    assert_eq!(fx.sha_of("feat/login"), c3);
}

#[test]
fn a_diverged_local_branch_is_refused() {
    let fx = fixture();
    let c2 = fx.commit_on("main", "C2");
    let c3 = fx.commit_on(&c2, "C3");
    let c4 = fx.commit_on(&c2, "C4");
    fx.git(&["branch", "feat/login", &c3]);
    fx.set_origin("feat/login", &c4);
    fx.pr(12, "feat/login", &c4);
    let before = fx.state();

    let error = fx.open(12).unwrap_err();

    assert_eq!(
        error,
        "Local branch feat/login and origin/feat/login have diverged. Reconcile them, then try again."
    );
    assert_eq!(fx.state(), before);
}

#[test]
fn an_occupied_folder_is_refused() {
    let fx = fixture();
    let c1 = fx.commit_on("main", "C1");
    let c2 = fx.commit_on(&c1, "C2");
    fx.git(&["branch", "feat/login", &c1]);
    fx.set_origin("feat/login", &c2);
    fx.pr(12, "feat/login", &c2);
    std::fs::create_dir_all(fx.nergal_dir("pr-12")).unwrap();
    std::fs::write(fx.nergal_dir("pr-12").join("keep.txt"), "mine\n").unwrap();
    let before = fx.state();

    let error = fx.open(12).unwrap_err();

    assert!(
        error.contains(".worktrees/nergal/pr-12 already exists"),
        "{error}"
    );
    assert_eq!(fx.state(), before);
    assert!(fx.nergal_dir("pr-12").join("keep.txt").exists());
}

#[test]
fn a_branch_that_cannot_be_marked_to_be_kept_is_not_opened() {
    let fx = fixture();
    let c2 = fx.remote_only("feat/login");
    fx.pr(12, "feat/login", &c2);
    let before = fx.state();
    std::fs::write(fx.repo.join(".git").join("config.lock"), "").unwrap();

    let error = fx.open(12).unwrap_err();

    assert!(error.contains("could not lock config file"), "{error}");
    assert_eq!(fx.state(), before);
    assert!(!fx.nergal_dir("pr-12").exists());
}

#[test]
fn a_failure_after_the_first_change_is_undone() {
    let fx = fixture();
    let c1 = fx.commit_on("main", "C1");
    let c2 = fx.commit_on(&c1, "C2");
    fx.git(&["branch", "feat/login", &c1]);
    fx.set_origin("feat/login", &c2);
    fx.pr(12, "feat/login", &c2);
    fx.failing_checkout_hook();
    let before = fx.state();

    let error = fx.open(12).unwrap_err();

    assert!(error.contains("git worktree add failed"), "{error}");
    assert_eq!(fx.sha_of("feat/login"), c1);
    assert_eq!(fx.state(), before);
    assert!(!fx.nergal_dir("pr-12").exists());
}

#[test]
fn a_failure_after_creating_the_branch_leaves_no_branch_or_settings() {
    let fx = fixture();
    let c2 = fx.remote_only("feat/login");
    fx.pr(12, "feat/login", &c2);
    fx.failing_checkout_hook();
    let before = fx.state();

    let error = fx.open(12).unwrap_err();

    assert!(error.contains("git worktree add failed"), "{error}");
    assert!(!fx.has_branch("feat/login"));
    assert_eq!(fx.state(), before);
    assert!(!fx.nergal_dir("pr-12").exists());
}

const MID_OPERATION: &str =
    "Branch feat/login is in the middle of a rebase or bisect. Finish it, then try again.";

#[test]
fn a_branch_in_a_rebase_is_refused() {
    let fx = fixture();
    let docs = fx.nergal_dir("docs");
    let sha = fx.mid_rebase(&docs, "feat/login");
    fx.session("docs", Some(&docs), Some("feat/login"), 1);
    fx.pr(12, "feat/login", &sha);
    let before = fx.state();

    let error = fx.open(12).unwrap_err();

    assert_eq!(error, MID_OPERATION);
    assert_eq!(fx.state(), before);
}

#[test]
fn a_branch_in_a_bisect_is_refused() {
    let fx = fixture();
    let c1 = fx.commit_on("main", "C1");
    let c2 = fx.commit_on(&c1, "C2");
    let c3 = fx.commit_on(&c2, "C3");
    fx.git(&["branch", "feat/login", &c3]);
    fx.set_origin("feat/login", &c3);
    fx.pr(12, "feat/login", &c3);
    let wt = fx.root.join("bisecting");
    fx.add_worktree(&wt, "feat/login");
    git(&wt, &["bisect", "start", "HEAD", "main"]);
    let before = fx.state();

    let error = fx.open(12).unwrap_err();

    assert_eq!(error, MID_OPERATION);
    assert_eq!(fx.state(), before);
}

#[test]
fn a_deleted_worktree_in_a_rebase_does_not_block() {
    let fx = fixture();
    let wt = fx.root.join("scratch");
    let sha = fx.mid_rebase(&wt, "feat/login");
    fx.pr(12, "feat/login", &sha);
    std::fs::remove_dir_all(&wt).unwrap();

    let opened = fx.open(12).unwrap();

    assert!(opened.created);
    assert_eq!(fx.sha_of("feat/login"), sha);
    assert_eq!(
        git(&fx.nergal_dir("pr-12"), &["branch", "--show-current"]),
        "feat/login"
    );
}

#[test]
fn a_session_deleted_in_a_rebase_is_named() {
    let fx = fixture();
    let docs = fx.nergal_dir("docs");
    let sha = fx.mid_rebase(&docs, "nergal/docs");
    fx.session("docs", Some(&docs), Some("nergal/docs"), 1);
    fx.pr(12, "nergal/docs", &sha);
    std::fs::remove_dir_all(&docs).unwrap();
    let before = fx.state();

    let error = fx.open(12).unwrap_err();

    assert_eq!(error, gone_message("docs", "nergal/docs"));
    assert_eq!(fx.state(), before);
}

#[test]
fn a_pull_request_from_a_fork_is_refused() {
    let fx = fixture();
    let main = fx.sha_of("main");
    fx.pr_with(9, "main", &main, true, "OPEN");
    let fetched = fx.count_fetches();
    let before = fx.state();

    let error = fx.open(9).unwrap_err();

    assert_eq!(
        error,
        "PR #9 comes from a fork. Check it out by hand, for example with: gh pr checkout 9"
    );
    assert!(!fetched.exists());
    assert_eq!(fx.state(), before);
}

#[test]
fn a_hostile_branch_name_never_reaches_git() {
    let fx = fixture();
    let main = fx.sha_of("main");
    let fetched = fx.count_fetches();
    let before = fx.state();

    for name in [
        "--upload-pack=x",
        "-D",
        "x:refs/heads/main",
        "+refs/heads/*",
        "feat/../../main",
        "a b",
    ] {
        fx.pr(12, name, &main);

        let error = fx.open(12).unwrap_err();

        assert!(error.contains("not a valid ref name"), "{name}: {error}");
        assert!(!fetched.exists(), "{name} was fetched");
        assert_eq!(fx.state(), before, "{name}");
    }
}

#[test]
fn a_branch_of_another_repository_is_refused() {
    let fx = fixture();
    let c2 = fx.commit_on("main", "C2");
    let elsewhere = fx.commit_on("main", "C9 kept locally");
    fx.set_origin("feat/login", &c2);
    let before = fx.state();

    let unknown = "c9".repeat(20);
    for head in [unknown.as_str(), elsewhere.as_str()] {
        fx.pr(12, "feat/login", head);

        let error = fx.open(12).unwrap_err();

        assert_eq!(
            error,
            "origin does not hold the branch of PR #12: feat/login on origin does not contain the pull request head commit."
        );
        assert_eq!(fx.state(), before);
    }
}

#[cfg(target_os = "linux")]
#[test]
fn a_read_of_the_pull_request_that_does_not_answer_is_stopped() {
    let fx = fixture();
    let stuck = fx.root.join("gh-stuck");
    script(&stuck, "sleep 20");
    let gh = GhBin::new(&stuck).with_deadline(Instant::now() + Duration::from_millis(300));
    let started = Instant::now();

    let error = open_pr_branch_session_core(
        &fx.db,
        &gh,
        OpenPrBranch {
            workspace_id: WS,
            pr_number: 12,
            active_session_id: None,
            accepted_commit: None,
            fetch_limit: Duration::from_secs(60),
            ts: 1_700_000_000,
            agent_capabilities: vec![],
        },
    )
    .unwrap_err();

    assert!(
        error.starts_with("Could not read PR #12 from GitHub:"),
        "{error}"
    );
    assert!(error.contains("timed out"), "{error}");
    assert!(started.elapsed() < Duration::from_secs(10));
}

#[test]
fn a_merged_pull_request_whose_branch_is_gone_is_refused() {
    let fx = fixture();
    let main = fx.sha_of("main");
    fx.pr_with(4, "feat/old", &main, false, "MERGED");

    let error = fx.open(4).unwrap_err();

    assert_eq!(
        error,
        "Branch feat/old no longer exists on origin (PR #4 is merged)."
    );
    assert!(fx.session_ids().is_empty());
    assert!(!fx.has_branch("feat/old"));
}

#[cfg(target_os = "linux")]
#[test]
fn a_fetch_that_does_not_answer_is_stopped() {
    let fx = fixture();
    let c2 = fx.remote_only("feat/login");
    fx.pr(12, "feat/login", &c2);
    fx.on_fetch("sleep 20");
    let gh = GhBin::new(fx.root.join("gh")).with_deadline(Instant::now() + Duration::from_secs(30));
    let started = Instant::now();

    let error = open_pr_branch_session_core(
        &fx.db,
        &gh,
        OpenPrBranch {
            workspace_id: WS,
            pr_number: 12,
            active_session_id: None,
            accepted_commit: None,
            fetch_limit: Duration::from_millis(500),
            ts: 1_700_000_000,
            agent_capabilities: vec![],
        },
    )
    .unwrap_err();

    assert!(
        error.starts_with("Could not fetch feat/login from origin:"),
        "{error}"
    );
    assert!(error.contains("timed out"), "{error}");
    assert!(started.elapsed() < Duration::from_secs(10));
    assert!(!fx.has_branch("feat/login"));
}

/// A branch checked out by a session or by hand must be answered without a fetch.
fn assert_not_fetched(fetched: &Path) {
    assert!(!fetched.exists(), "a checked-out branch was fetched");
}

#[test]
fn the_session_that_has_the_branch_checked_out_is_opened() {
    let fx = fixture();
    let c2 = fx.commit_on("main", "C2");
    fx.git(&["branch", "feat/login", &c2]);
    fx.pr(12, "feat/login", &c2);
    let wt = fx.nergal_dir("login");
    fx.add_worktree(&wt, "feat/login");
    fx.session("S1", Some(&wt), Some("feat/login"), 1);
    let fetched = fx.count_fetches();
    let before = fx.state();

    let opened = fx.open(12).unwrap();

    assert_eq!(opened.session.id, "S1");
    assert!(!opened.created);
    assert_eq!(fx.state(), before);
    assert_not_fetched(&fetched);
}

#[test]
fn a_session_on_the_main_checkout_is_opened() {
    let fx = fixture();
    fx.git(&["checkout", "-q", "-b", "feat/login"]);
    let head = fx.sha_of("feat/login");
    fx.pr(12, "feat/login", &head);
    fx.session("R1", None, None, 10);
    fx.session("R2", None, None, 20);
    let fetched = fx.count_fetches();

    assert_eq!(fx.open(12).unwrap().session.id, "R2");
    assert_eq!(fx.open_as(12, Some("R1")).unwrap().session.id, "R1");
    assert_eq!(fx.worktrees(), 1);
    assert_not_fetched(&fetched);
}

#[test]
fn a_checkout_with_no_session_is_explained() {
    let fx = fixture();
    fx.git(&["checkout", "-q", "-b", "feat/login"]);
    let head = fx.sha_of("feat/login");
    fx.pr(12, "feat/login", &head);
    let fetched = fx.count_fetches();
    let before = fx.state();

    let error = fx.open(12).unwrap_err();

    assert_eq!(
        error,
        format!(
            "Branch feat/login is checked out in {} and no session uses it.",
            text(&fx.repo)
        )
    );
    assert_eq!(fx.state(), before);
    assert_not_fetched(&fetched);
}

#[test]
fn a_locked_worktree_without_its_folder_still_counts() {
    let fx = fixture();
    let c2 = fx.remote_only("feat/login");
    fx.git(&["branch", "feat/login", &c2]);
    fx.pr(12, "feat/login", &c2);
    let usb = fx.root.join("usb-login");
    fx.add_worktree(&usb, "feat/login");
    fx.git(&["worktree", "lock", &text(&usb)]);
    std::fs::remove_dir_all(&usb).unwrap();
    let before = fx.state();

    let error = fx.open(12).unwrap_err();

    assert_eq!(
        error,
        format!(
            "Branch feat/login is checked out in {} and no session uses it.",
            text(&usb)
        )
    );
    assert_eq!(fx.state(), before);
}

#[test]
fn a_deleted_worktree_with_no_session_is_replaced() {
    let fx = fixture();
    let c2 = fx.commit_on("main", "C2");
    fx.git(&["branch", "feat/login", &c2]);
    fx.set_origin("feat/login", &c2);
    fx.pr(12, "feat/login", &c2);
    let old = fx.root.join("old-login");
    fx.add_worktree(&old, "feat/login");
    std::fs::remove_dir_all(&old).unwrap();

    let opened = fx.open(12).unwrap();

    assert!(opened.created);
    assert_eq!(opened.session.worktree_path, Some(fx.nergal_dir("pr-12")));
    assert_eq!(fx.worktrees(), 2);
}

#[test]
fn a_session_whose_folder_is_gone_is_named() {
    let fx = fixture();
    let c2 = fx.remote_only("nergal/docs");
    fx.git(&["branch", "nergal/docs", &c2]);
    fx.pr(12, "nergal/docs", &c2);
    let docs = fx.nergal_dir("docs");
    fx.add_worktree(&docs, "nergal/docs");
    fx.session("docs", Some(&docs), Some("nergal/docs"), 1);
    std::fs::remove_dir_all(&docs).unwrap();
    let before = fx.state();

    let error = fx.open(12).unwrap_err();

    assert_eq!(error, gone_message("docs", "nergal/docs"));
    assert_eq!(fx.state(), before);
}

#[test]
fn a_session_that_left_its_branch_is_named() {
    let fx = fixture();
    let c2 = fx.remote_only("nergal/docs");
    fx.git(&["branch", "nergal/docs", &c2]);
    fx.pr(12, "nergal/docs", &c2);
    let docs = fx.nergal_dir("docs");
    fx.add_worktree(&docs, "nergal/docs");
    fx.session("docs", Some(&docs), Some("nergal/docs"), 1);
    git(&docs, &["checkout", "-q", "-b", "other"]);
    let before = fx.state();

    let error = fx.open(12).unwrap_err();

    assert_eq!(
        error,
        "Session docs was opened on nergal/docs, but its worktree is now on another branch."
    );
    assert_eq!(fx.state(), before);
}

/// A session opened on `branch` through the pull request, with all commits on origin.
fn opened_from_pr(fx: &Fixture, number: u32, branch: &str) -> Session {
    let c2 = fx.remote_only(branch);
    fx.pr(number, branch, &c2);
    let session = fx.open(number).unwrap().session;
    fx.git(&["fetch", "-q", "origin"]);
    session
}

#[test]
fn deleting_the_session_keeps_the_branch() {
    let fx = fixture();
    let session = opened_from_pr(&fx, 12, "feat/login");
    let sha = fx.sha_of("feat/login");
    let worktree = session.worktree_path.unwrap();

    let notices = notices_after_removal(
        remove_worktree(&fx.repo, &worktree),
        &fx.repo,
        session.worktree_branch.as_deref(),
        None,
        &fx.root.join("deleted.log"),
    )
    .unwrap();

    assert!(!worktree.exists());
    assert!(fx.has_branch("feat/login"), "feat/login was deleted");
    assert_eq!(fx.sha_of("feat/login"), sha);
    let messages: Vec<&str> = notices.iter().map(|n| n.message.as_str()).collect();
    assert_eq!(messages, vec![KEPT]);
}

struct NoEffects;

impl CleanupEffects for NoEffects {
    fn session_forgotten(&self) {}
    fn threads_deleted(&self, _ids: &[String]) {}
}

#[test]
fn cleanup_after_a_merge_keeps_the_branch() {
    let fx = fixture();
    fx.session("root", None, None, 1);
    let session = opened_from_pr(&fx, 12, "feat/login");
    let sha = fx.sha_of("feat/login");

    let result = cleanup_merged_session_core(
        &fx.db,
        &AgentRuntimeState::bootstrap().unwrap(),
        &NoEffects,
        &session.id,
    )
    .unwrap();

    assert!(!session.worktree_path.unwrap().exists());
    assert!(fx.has_branch("feat/login"), "feat/login was deleted");
    assert_eq!(fx.sha_of("feat/login"), sha);
    assert!(
        result
            .warnings
            .iter()
            .any(|w| w.contains("feat/login kept")),
        "{:?}",
        result.warnings
    );
}

#[test]
fn deleting_the_workspace_keeps_the_branch() {
    let fx = fixture();
    let login = opened_from_pr(&fx, 12, "feat/login");
    let done = opened_from_pr(&fx, 13, "feat/done");
    let worktree = login.worktree_path.clone().unwrap();
    std::fs::write(worktree.join("unpushed.txt"), "u\n").unwrap();
    git(&worktree, &["add", "."]);
    git(&worktree, &["commit", "-q", "-m", "unpushed"]);
    let (login_sha, done_sha) = (fx.sha_of("feat/login"), fx.sha_of("feat/done"));

    let preview = workspace_delete::preview(&fx.db, WS).unwrap();
    let gathered = workspace_delete::gather(&fx.db, WS, &fx.root.join("no-obsidian.toml")).unwrap();
    let removed = workspace_delete::remove(gathered, &[], &fx.root.join("deleted.log"));
    workspace_delete::finish(
        &fx.db,
        &AgentRuntimeState::bootstrap().unwrap(),
        &NoEffects,
        removed,
    )
    .unwrap();

    assert!(!worktree.exists());
    assert!(!done.worktree_path.unwrap().exists());
    assert!(fx.has_branch("feat/login"), "feat/login was deleted");
    assert!(fx.has_branch("feat/done"), "feat/done was deleted");
    assert_eq!(fx.sha_of("feat/login"), login_sha);
    assert_eq!(fx.sha_of("feat/done"), done_sha);
    assert!(preview.branches.is_empty(), "{:?}", preview.branches);
}

/// The path of session and workspace delete.
fn assert_kept_by_drop(fx: &Fixture, branch: &str) {
    let outcome = drop_session_branch(&fx.repo, branch, None, &fx.root.join("deleted.log"));
    assert!(matches!(outcome, BranchOutcome::Kept { .. }), "{outcome:?}");
}

#[test]
fn a_renamed_pull_request_branch_is_still_kept() {
    let fx = fixture();
    let session = opened_from_pr(&fx, 12, "feat/login");
    remove_worktree(&fx.repo, &session.worktree_path.unwrap()).unwrap();
    fx.git(&["branch", "-m", "feat/login", "feat/renamed"]);

    assert_kept_by_drop(&fx, "feat/renamed");
    let refused = delete_branch(&fx.repo, "feat/renamed");

    assert!(refused.is_err());
    assert!(fx.has_branch("feat/renamed"));
}

#[test]
fn a_keep_mark_that_cannot_be_read_keeps_the_branch() {
    let fx = fixture();
    fx.git(&["branch", "feat/login"]);
    fx.git(&["config", "branch.feat/login.nergalKeep", "garbage"]);

    assert_kept_by_drop(&fx, "feat/login");
    let refused = delete_branch(&fx.repo, "feat/login");

    assert!(refused.is_err());
    assert!(fx.has_branch("feat/login"));
}

#[test]
fn a_session_whose_folder_is_gone_reports_an_unknown_branch() {
    let fx = fixture();
    fx.git(&["branch", "feat/login"]);
    let wt = fx.nergal_dir("login");
    fx.add_worktree(&wt, "feat/login");
    fx.session("S1", Some(&wt), Some("feat/login"), 1);
    std::fs::remove_dir_all(&wt).unwrap();

    let info = get_session_git_info_blocking(&fx.db, "S1".to_string()).unwrap();

    assert_eq!(info.branch, "unknown");
}
