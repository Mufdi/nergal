use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Output;
use std::time::{Duration, Instant, SystemTime};

use serde_json::json;

use super::*;
use crate::ctl::commands::git_files_support::{
    FREE, Gf, ON, caller, git as sh_git, init_repo, reason,
};
use crate::worktree::GhBin;

const LIMIT: Duration = Duration::from_secs(1);
const GRACE: Duration = Duration::from_secs(5);

/// Ends what a failing test would leave behind. Only a pid that one of the test's own scripts
/// recorded is signalled, and only while that process still runs inside the test's directory, so
/// a recycled id is never hit.
struct Sandbox {
    _dir: tempfile::TempDir,
    root: PathBuf,
}

impl Sandbox {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        Self { _dir: dir, root }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.root.join(name)
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        kill_recorded(&self.root);
    }
}

struct Leftovers(PathBuf);

impl Drop for Leftovers {
    fn drop(&mut self) {
        kill_recorded(&self.0);
    }
}

fn kill_recorded(root: &Path) {
    let Ok(entries) = std::fs::read_dir(root) else {
        return;
    };
    for path in entries.flatten().map(|entry| entry.path()) {
        if path.extension().is_none_or(|ext| ext != "pid") {
            continue;
        }
        let Some(pid) = recorded(&path) else {
            continue;
        };
        let ours =
            std::fs::read_link(format!("/proc/{pid}/cwd")).is_ok_and(|cwd| cwd.starts_with(root));
        if ours {
            unsafe { libc::kill(pid, libc::SIGKILL) };
        }
    }
}

fn recorded(path: &Path) -> Option<i32> {
    let text = std::fs::read_to_string(path).ok()?;
    let pid: i32 = text.strip_suffix('\n')?.parse().ok()?;
    (pid > 1).then_some(pid)
}

fn alive(pid: i32) -> bool {
    assert!(pid > 1);
    unsafe { libc::kill(pid, 0) == 0 }
}

async fn until(what: &str, mut condition: impl FnMut() -> bool) {
    let give_up = Instant::now() + GRACE;
    while !condition() {
        assert!(Instant::now() < give_up, "timed out waiting for {what}");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

async fn pid_in(path: &Path) -> i32 {
    until("a recorded process id", || recorded(path).is_some()).await;
    recorded(path).unwrap()
}

/// Runs `script` as the shell alias of a real `git`, so `$PPID` in it is the `git` process.
fn alias(dir: &Path, script: &str) -> std::io::Result<Output> {
    let definition = format!("alias.probe=!{script}");
    crate::worktree::git()
        .args(["-c", definition.as_str(), "probe"])
        .current_dir(dir)
        .output()
}

fn local_pools(limit: Duration) -> Pools {
    Pools::new(1, 1).with_read_limit(limit)
}

async fn alias_read(pools: &Pools, dir: &Path, script: String) -> Result<(), CtlError> {
    let dir = dir.to_path_buf();
    run_read(pools, Pool::Local, Some(&dir.clone()), move || {
        alias(&dir, &script).map(|_| ()).map_err(|e| e.to_string())
    })
    .await
}

fn script_file(path: &Path, body: &str) {
    std::fs::write(path, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

#[tokio::test]
async fn a_hung_read_is_killed_and_frees_its_slot() {
    let sandbox = Sandbox::new();
    let (git_pid, sleep_pid) = (sandbox.path("git.pid"), sandbox.path("sleep.pid"));
    let pools = local_pools(LIMIT);
    let script = format!(
        "echo $PPID > '{}'; sleep 30 & echo $! > '{}'; wait",
        git_pid.display(),
        sleep_pid.display()
    );

    let result = alias_read(&pools, &sandbox.root, script).await;

    assert_eq!(result.unwrap_err().reason, "command_timeout");
    let pid = pid_in(&git_pid).await;
    until("the slot and the git process", || {
        pools.local.available_permits() == 1 && !alive(pid)
    })
    .await;
}

#[tokio::test]
async fn a_grandchild_dies_with_its_read() {
    let sandbox = Sandbox::new();
    let sleep_pid = sandbox.path("sleep.pid");
    let pools = local_pools(LIMIT);
    let script = format!("sleep 30 & echo $! > '{}'; wait", sleep_pid.display());

    let result = alias_read(&pools, &sandbox.root, script).await;

    assert_eq!(result.unwrap_err().reason, "command_timeout");
    let pid = pid_in(&sleep_pid).await;
    until("the sleep process to die", || !alive(pid)).await;
}

#[tokio::test]
async fn a_process_that_ignores_the_first_signal_is_still_killed() {
    let sandbox = Sandbox::new();
    let (shell_pid, sleep_pid) = (sandbox.path("shell.pid"), sandbox.path("sleep.pid"));
    let pools = local_pools(LIMIT);
    // With its output closed, the process gives no other sign that it is still running.
    let script = format!(
        "trap '' TERM; exec >/dev/null 2>&1; echo $$ > '{}'; sleep 30 & echo $! > '{}'; wait",
        shell_pid.display(),
        sleep_pid.display()
    );

    let result = alias_read(&pools, &sandbox.root, script).await;

    assert_eq!(result.unwrap_err().reason, "command_timeout");
    let (shell, sleep) = (pid_in(&shell_pid).await, pid_in(&sleep_pid).await);
    until("the deaf processes and the slot", || {
        !alive(shell) && !alive(sleep) && pools.local.available_permits() == 1
    })
    .await;
}

#[tokio::test]
async fn a_hung_gh_read_is_killed_with_its_children() {
    let sandbox = Sandbox::new();
    let sleep_pid = sandbox.path("sleep.pid");
    let program = sandbox.path("gh");
    script_file(
        &program,
        &format!("sleep 30 & echo $! > '{}'; wait", sleep_pid.display()),
    );
    let pools = local_pools(LIMIT);
    let (gh, dir) = (GhBin::new(&program), sandbox.root.clone());

    let result = run_read(&pools, Pool::Network, Some(&sandbox.root), move || {
        gh.run(&["pr", "list"], &dir)
            .map(|_| ())
            .map_err(|e| e.to_string())
    })
    .await;

    assert_eq!(result.unwrap_err().reason, "command_timeout");
    let pid = pid_in(&sleep_pid).await;
    until("the sleep process and the slot", || {
        !alive(pid) && pools.network.available_permits() == 1
    })
    .await;
}

#[tokio::test]
async fn a_read_process_can_clean_up_before_it_dies() {
    let sandbox = Sandbox::new();
    let (sleep_pid, termed) = (sandbox.path("sleep.pid"), sandbox.path("termed"));
    let pools = local_pools(LIMIT);
    let script = format!(
        "trap 'touch \"{}\"; exit 0' TERM; sleep 30 & echo $! > '{}'; wait",
        termed.display(),
        sleep_pid.display()
    );

    let result = alias_read(&pools, &sandbox.root, script).await;

    assert_eq!(result.unwrap_err().reason, "command_timeout");
    until("the file `termed`", || termed.exists()).await;
}

#[tokio::test]
async fn a_cut_gh_call_ends_the_merge_dialog_as_a_timeout() {
    let mut gf = Gf::new(ON);
    let _leftovers = Leftovers(gf.root().canonicalize().unwrap());
    gf.workspace("W1");
    gf.session("S1", "W1");
    let pid_file = gf.root().join("gh.pid");
    let program = gf.stub_gh(&format!(
        "if [ \"$1 $2\" = \"pr view\" ]; then echo $$ > '{}'; exec sleep 30; fi",
        pid_file.display()
    ));
    gf.use_gh(program);
    let pools = Pools::new(8, 4).with_read_limit(Duration::from_secs(6));
    gf.runtime(|ctl| ctl.with_pools(pools));
    gf.deny();

    let out = gf
        .run(
            &caller("S1"),
            "pr.merge",
            json!({"workspace_id": "W1", "pr_number": 7}),
        )
        .await;

    assert!(pid_file.exists(), "`gh pr view` started: {out}");
    assert_eq!(reason(&out), "command_timeout", "{out}");
    assert_eq!(gf.prompts(), 0, "no dialog for a cut call");
}

#[tokio::test]
async fn a_grandchild_holding_the_output_cannot_keep_the_slot() {
    let sandbox = Sandbox::new();
    let sleep_pid = sandbox.path("sleep.pid");
    let pools = local_pools(LIMIT);
    let script = format!("sleep 30 & echo $! > '{}'", sleep_pid.display());

    let result = alias_read(&pools, &sandbox.root, script).await;

    assert_eq!(result.unwrap_err().reason, "command_timeout");
    let pid = pid_in(&sleep_pid).await;
    until("the sleep process and the slot", || {
        !alive(pid) && pools.local.available_permits() == 1
    })
    .await;
}

#[cfg(target_os = "linux")]
#[tokio::test]
async fn a_grandchild_that_left_the_group_cannot_keep_the_slot() {
    let sandbox = Sandbox::new();
    let sleep_pid = sandbox.path("sleep.pid");
    let pools = local_pools(LIMIT);
    let script = format!("setsid sleep 30 & echo $! > '{}'", sleep_pid.display());

    let result = alias_read(&pools, &sandbox.root, script).await;

    assert_eq!(result.unwrap_err().reason, "command_timeout");
    pid_in(&sleep_pid).await;
    until("the slot", || pools.local.available_permits() == 1).await;
}

#[tokio::test]
async fn a_chain_of_commands_stops_at_the_deadline() {
    let sandbox = Sandbox::new();
    let (sleep_pid, second) = (sandbox.path("sleep.pid"), sandbox.path("second"));
    let pools = local_pools(LIMIT);
    let dir = sandbox.root.clone();
    let hang = format!("sleep 30 & echo $! > '{}'; wait", sleep_pid.display());
    let touch = format!("touch '{}'", second.display());

    let result = run_read(&pools, Pool::Local, Some(&sandbox.root), move || {
        let _ = alias(&dir, &hang);
        let _ = alias(&dir, &touch);
        Ok(())
    })
    .await;

    assert_eq!(result.unwrap_err().reason, "command_timeout");
    until("the slot", || pools.local.available_permits() == 1).await;
    assert!(!second.exists(), "no command starts after the deadline");
}

#[tokio::test]
async fn a_git_status_of_a_read_leaves_the_index_unwritten() {
    let sandbox = Sandbox::new();
    let repo = sandbox.path("repo");
    init_repo(&repo);
    let names = ["a.txt", "b.txt", "c.txt", "d.txt"];
    for name in names {
        std::fs::write(repo.join(name), name).unwrap();
    }
    sh_git(&repo, &["add", "."]);
    sh_git(&repo, &["commit", "-q", "-m", "files"]);
    let stamp = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000);
    for name in names.into_iter().chain(["README.md"]) {
        std::fs::File::options()
            .write(true)
            .open(repo.join(name))
            .unwrap()
            .set_modified(stamp)
            .unwrap();
    }
    let index = repo.join(".git/index");
    let before = std::fs::read(&index).unwrap();
    let status = |repo: PathBuf| {
        move || {
            let out = crate::worktree::git()
                .args(["status", "--porcelain"])
                .current_dir(&repo)
                .output()
                .map_err(|e| e.to_string())?;
            Ok((out.status.success(), out.stdout))
        }
    };
    let pools = local_pools(Duration::from_secs(30));

    let read = run_read(&pools, Pool::Local, Some(&repo), status(repo.clone()))
        .await
        .unwrap();
    let after_read = std::fs::read(&index).unwrap();
    let effect = run_effect(Some(&repo), status(repo.clone())).await.unwrap();
    let after_effect = std::fs::read(&index).unwrap();

    assert_eq!(read, (true, Vec::new()));
    assert_eq!(effect, (true, Vec::new()));
    assert!(before == after_read, "the read rewrote the index");
    assert!(before != after_effect, "the other command refreshes it");
}

#[tokio::test]
async fn a_cut_git_diff_leaves_no_index_lock() {
    let sandbox = Sandbox::new();
    let repo = sandbox.path("repo");
    init_repo(&repo);
    let file = repo.join("a.txt");
    std::fs::write(&file, "a\n").unwrap();
    sh_git(&repo, &["add", "a.txt"]);
    sh_git(&repo, &["commit", "-q", "-m", "a"]);
    // Git runs the filter from the top of the repository, which is where the cleanup looks.
    let locked = repo.join("locked.pid");
    let _leftovers = Leftovers(repo.clone());
    let clean = sandbox.path("clean.sh");
    script_file(
        &clean,
        &format!(
            "if [ -e .git/index.lock ]; then echo $$ > '{}'; sleep 30 & echo $! > sleep.pid; wait; fi\nexec cat",
            locked.display()
        ),
    );
    sh_git(
        &repo,
        &[
            "config",
            "filter.slow.clean",
            &format!("sh '{}'", clean.display()),
        ],
    );
    std::fs::write(repo.join(".git/info/attributes"), "a.txt filter=slow\n").unwrap();
    std::fs::File::options()
        .write(true)
        .open(&file)
        .unwrap()
        .set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000))
        .unwrap();
    let pools = local_pools(Duration::from_secs(2));
    let dir = repo.clone();

    let result = run_read(&pools, Pool::Local, Some(&repo), move || {
        crate::worktree::git()
            .args(["diff", "HEAD"])
            .current_dir(&dir)
            .output()
            .map(|_| ())
            .map_err(|e| e.to_string())
    })
    .await;

    assert_eq!(result.unwrap_err().reason, "command_timeout");
    assert!(locked.exists(), "the filter ran while git held the lock");
    until("the slot", || pools.local.available_permits() == 1).await;
    assert!(!repo.join(".git/index.lock").exists());
}

#[tokio::test]
async fn a_write_outlives_the_read_limit() {
    let mut gf = Gf::new(FREE);
    let repo = gf.workspace("W1");
    let worktree = gf.worktree_session("S1", "W1", &repo, "nergal/x");
    gf.short_read_limit();
    let done = gf.root().join("done");
    script_file(
        &repo.join(".git/hooks/pre-commit"),
        &format!("sleep 2\ntouch '{}'", done.display()),
    );
    std::fs::write(worktree.join("a.txt"), "1\n").unwrap();
    sh_git(&worktree, &["add", "a.txt"]);

    let out = gf
        .run(&caller("S1"), "git.commit", json!({"message": "add a"}))
        .await;

    assert_eq!(out["ok"], true, "{out}");
    assert!(done.exists(), "the hook of the commit ran to its end");
}

#[tokio::test]
async fn a_read_that_ends_in_time_returns_its_whole_output() {
    let sandbox = Sandbox::new();
    let pools = local_pools(Duration::from_secs(30));
    let dir = sandbox.root.clone();

    let out = run_read(&pools, Pool::Local, Some(&sandbox.root), move || {
        alias(&dir, "head -c 3000000 /dev/zero").map_err(|e| e.to_string())
    })
    .await
    .unwrap();

    assert!(out.status.success());
    assert_eq!(out.stdout.len(), 3_000_000);
    assert!(out.stdout.iter().all(|byte| *byte == 0));
}
