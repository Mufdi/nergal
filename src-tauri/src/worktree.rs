use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use anyhow::{Context, Result};

use crate::platform_spawn::NoWindow;

pub(crate) mod read_run;
use read_run::Git;

/// A `git` command with its console window suppressed on Windows. Every git
/// invocation here runs in the background; without this each would flash a
/// `cmd` window on Windows. No-op off Windows. Inside a `NoPrompt` guard it also
/// refuses every credential prompt, so an unattended caller fails fast.
pub(crate) fn git() -> Git {
    let mut c = Command::new("git");
    c.no_window();
    if current_guard_is_read() {
        // A repo config can point fsmonitor or a hook at any command; a hung one would hold a
        // ctl read permit past its deadline, so reads never start either.
        c.args([
            "-c",
            "core.fsmonitor=false",
            "-c",
            "core.hooksPath=/dev/null",
        ]);
        // `git status` otherwise rewrites the index under a lock that a killed read would leave.
        c.env("GIT_OPTIONAL_LOCKS", "0");
    }
    apply_no_prompt(&mut c, false);
    Git::new(c)
}

/// Snapshot of the process environment variables that decide whether Nergal may add its own
/// SSH override; injected so a test never reads or sets the real process environment.
#[derive(Debug, Clone, Default)]
pub struct EnvView {
    pub git_ssh_command: Option<String>,
    pub git_ssh: Option<String>,
    pub extra_env: Vec<(String, String)>,
}

impl EnvView {
    pub fn process() -> Self {
        Self {
            git_ssh_command: std::env::var("GIT_SSH_COMMAND").ok(),
            git_ssh: std::env::var("GIT_SSH").ok(),
            extra_env: Vec::new(),
        }
    }
}

#[derive(Debug, Clone)]
struct NoPromptState {
    ssh_named_in_env: bool,
    cwd: Option<PathBuf>,
    /// Probed on the first git or gh start: most ctl reads (plans, files, tasks) never start one.
    batch_ssh: Option<bool>,
    extra_env: Vec<(String, String)>,
    read: bool,
}

impl NoPromptState {
    fn resolved(&mut self) -> bool {
        *self.batch_ssh.get_or_insert_with(|| {
            let env = EnvView {
                git_ssh_command: None,
                git_ssh: None,
                extra_env: self.extra_env.clone(),
            };
            !self.ssh_named_in_env && !core_ssh_command_configured(self.cwd.as_deref(), &env)
        })
    }
}

fn current_no_prompt() -> Option<(NoPromptState, bool)> {
    NO_PROMPT.with(|slot| {
        let mut slot = slot.borrow_mut();
        let state = slot.as_mut()?;
        let batch = state.resolved();
        Some((state.clone(), batch))
    })
}

fn current_guard_is_read() -> bool {
    NO_PROMPT.with(|slot| slot.borrow().as_ref().is_some_and(|state| state.read))
}

thread_local! {
    static NO_PROMPT: std::cell::RefCell<Option<NoPromptState>> = const { std::cell::RefCell::new(None) };
}

/// While alive, every `git` and `gh` child started from this thread refuses credential prompts
/// and (on unix) leaves the controlling terminal. The Tauri UI path never holds one, so a user
/// who started Nergal from a terminal can still answer a prompt there.
pub struct NoPrompt {
    previous: Option<NoPromptState>,
    _same_thread: std::marker::PhantomData<*const ()>,
}

impl NoPrompt {
    pub fn for_cwd(cwd: Option<&Path>, env: &EnvView) -> Self {
        Self::install(cwd, env, false)
    }

    pub fn for_read(cwd: Option<&Path>, env: &EnvView) -> Self {
        Self::install(cwd, env, true)
    }

    fn install(cwd: Option<&Path>, env: &EnvView, read: bool) -> Self {
        let state = NoPromptState {
            ssh_named_in_env: env.git_ssh_command.is_some() || env.git_ssh.is_some(),
            cwd: cwd.map(Path::to_path_buf),
            batch_ssh: None,
            extra_env: env.extra_env.clone(),
            read,
        };
        let previous = NO_PROMPT.with(|slot| slot.borrow_mut().replace(state));
        Self {
            previous,
            _same_thread: std::marker::PhantomData,
        }
    }
}

impl Drop for NoPrompt {
    fn drop(&mut self) {
        let previous = self.previous.take();
        NO_PROMPT.with(|slot| *slot.borrow_mut() = previous);
    }
}

#[cfg(test)]
pub fn no_prompt_probed() -> Option<bool> {
    NO_PROMPT.with(|slot| slot.borrow().as_ref().and_then(|state| state.batch_ssh))
}

#[cfg(test)]
pub fn no_prompt_active() -> bool {
    NO_PROMPT.with(|slot| slot.borrow().is_some())
}

fn core_ssh_command_configured(cwd: Option<&Path>, env: &EnvView) -> bool {
    let mut probe = Command::new("git");
    probe.no_window();
    if let Some(cwd) = cwd {
        probe.current_dir(cwd);
    }
    for (key, value) in &env.extra_env {
        probe.env(key, value);
    }
    probe
        .args(["config", "--get", "core.sshCommand"])
        .stdin(std::process::Stdio::null());
    read_run::output_of(&mut probe).is_ok_and(|out| out.status.success() && !out.stdout.is_empty())
}

fn apply_no_prompt(command: &mut Command, is_gh: bool) {
    let Some((state, batch_ssh)) = current_no_prompt() else {
        return;
    };
    command
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("SSH_ASKPASS_REQUIRE", "never")
        .env("GCM_INTERACTIVE", "never");
    if is_gh {
        command.env("GH_PROMPT_DISABLED", "1");
    }
    if batch_ssh {
        command.env("GIT_SSH_COMMAND", "ssh -o BatchMode=yes");
    }
    for (key, value) in &state.extra_env {
        command.env(key, value);
    }
    detach_from_terminal(command);
}

#[cfg(unix)]
fn detach_from_terminal(command: &mut Command) {
    use std::os::unix::process::CommandExt;
    // SAFETY: setsid is async-signal-safe and touches no memory of the forked child.
    unsafe {
        command.pre_exec(|| {
            libc::setsid();
            Ok(())
        });
    }
}

#[cfg(not(unix))]
fn detach_from_terminal(_command: &mut Command) {}

/// The environment of a bounded child, which `apply_no_prompt` cannot reach.
#[cfg(target_os = "linux")]
fn no_prompt_env(guard: Option<&(NoPromptState, bool)>) -> Vec<(String, String)> {
    let Some((state, batch_ssh)) = guard else {
        return Vec::new();
    };
    let mut env = vec![
        ("GIT_TERMINAL_PROMPT".to_string(), "0".to_string()),
        ("SSH_ASKPASS_REQUIRE".to_string(), "never".to_string()),
        ("GCM_INTERACTIVE".to_string(), "never".to_string()),
        ("GH_PROMPT_DISABLED".to_string(), "1".to_string()),
    ];
    if *batch_ssh {
        env.push((
            "GIT_SSH_COMMAND".to_string(),
            "ssh -o BatchMode=yes".to_string(),
        ));
    }
    env.extend(state.extra_env.iter().cloned());
    env
}

#[derive(Debug, Clone, Default)]
pub struct GhOutput {
    pub success: bool,
    pub stdout: String,
    pub stderr: String,
    pub truncated: bool,
    pub timed_out: bool,
}

pub const GH_HEAD_BYTES: usize = 1024 * 1024 + 1;

/// The `gh` program plus the optional deadline of the read it serves. Every `gh` call goes
/// through one, so a test replaces the binary with a stub and a ctl read bounds its whole chain.
#[derive(Debug, Clone)]
pub struct GhBin {
    pub program: PathBuf,
    pub deadline: Option<std::time::Instant>,
}

impl Default for GhBin {
    fn default() -> Self {
        Self {
            program: PathBuf::from("gh"),
            deadline: None,
        }
    }
}

impl GhBin {
    pub fn new(program: impl Into<PathBuf>) -> Self {
        Self {
            program: program.into(),
            deadline: None,
        }
    }

    pub fn with_deadline(mut self, deadline: std::time::Instant) -> Self {
        self.deadline = Some(deadline);
        self
    }

    pub fn run(&self, args: &[&str], cwd: &Path) -> std::io::Result<GhOutput> {
        #[cfg(unix)]
        if let Some(read) =
            read_run::current().or_else(|| self.deadline.map(read_run::Active::until))
        {
            return self.run_in_read(args, cwd, &read);
        }
        self.run_unbounded(args, cwd)
    }

    #[cfg(unix)]
    fn run_in_read(
        &self,
        args: &[&str],
        cwd: &Path,
        read: &read_run::Active,
    ) -> std::io::Result<GhOutput> {
        let mut command = Command::new(&self.program);
        command.args(args).current_dir(cwd);
        apply_no_prompt(&mut command, true);
        let until = self.deadline.map_or(read.at, |own| own.min(read.at));
        let run = read_run::run(&mut command, read, until, GH_HEAD_BYTES)?;
        Ok(GhOutput {
            success: run.status.is_some_and(|status| status.success()),
            truncated: run.stdout.len() >= GH_HEAD_BYTES || run.stderr.len() >= GH_HEAD_BYTES,
            stdout: String::from_utf8_lossy(&run.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&run.stderr).into_owned(),
            timed_out: run.status.is_none(),
        })
    }

    fn run_unbounded(&self, args: &[&str], cwd: &Path) -> std::io::Result<GhOutput> {
        let mut command = Command::new(&self.program);
        command.no_window().args(args).current_dir(cwd);
        apply_no_prompt(&mut command, true);
        let out = command.output()?;
        Ok(GhOutput {
            success: out.status.success(),
            stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
            truncated: false,
            timed_out: false,
        })
    }

    pub fn resolves(&self) -> bool {
        if self.program.components().count() > 1 {
            return self.program.is_file();
        }
        which::which(&self.program).is_ok()
    }
}

/// One deadline for a whole read, so chained `gh` calls cannot outlive its timeout.
pub struct ReadBudget {
    deadline: std::time::Instant,
}

impl ReadBudget {
    pub fn start(limit: std::time::Duration) -> Self {
        Self {
            deadline: std::time::Instant::now() + limit,
        }
    }

    pub fn deadline(&self) -> std::time::Instant {
        self.deadline
    }
}

/// Check whether a path is inside a git repository.
pub fn is_git_repo(path: &Path) -> bool {
    path.join(".git").exists()
}

/// Initialize a fresh git repository ("Init git" on a non-git workspace).
pub fn init_repo(path: &Path) -> Result<()> {
    let output = git()
        .args(["init"])
        .current_dir(path)
        .output()
        .context("failed to execute git init")?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        anyhow::bail!("git init failed: {stderr}");
    }
    Ok(())
}

/// List local branch names in the repository.
pub fn list_branches(repo_path: &Path) -> Result<Vec<String>> {
    let output = git()
        .args(["branch", "--list", "--format=%(refname:short)"])
        .current_dir(repo_path)
        .output()
        .context("failed to execute git branch --list")?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        anyhow::bail!("git branch --list failed: {stderr}");
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let branches: Vec<String> = stdout.lines().map(|l| l.to_string()).collect();
    Ok(branches)
}

/// Prefix shared by every per-call merge temp worktree directory under
/// `.worktrees/nergal/`. Each full name is `<PREFIX><pid>.<seq>`.
const MERGE_TMP_PREFIX: &str = "_merge_tmp.";

/// Process-local counter disambiguating concurrent `squash_merge` calls in
/// the same process (mirrors the `atomic_write.rs` `SEQ` technique) — pid
/// alone isn't enough since two merges can run on different threads of the
/// same process.
static MERGE_SEQ: AtomicU64 = AtomicU64::new(0);

/// Derive a per-call unique temp worktree path so concurrent merges into the
/// same repo never share (and thus never force-remove) each other's worktree.
fn derive_merge_tmp_dir(repo_path: &Path) -> PathBuf {
    let pid = std::process::id();
    let seq = MERGE_SEQ.fetch_add(1, Ordering::Relaxed);
    repo_path
        .join(".worktrees")
        .join("nergal")
        .join(format!("{MERGE_TMP_PREFIX}{pid}.{seq}"))
}

/// Whether `pid` is currently running. Used by the stale-sweep to tell a
/// crashed leftover temp worktree (owning pid dead — safe to remove) apart
/// from a concurrent in-flight merge (owning pid alive — must not touch).
/// `sysinfo`-only per the cross-platform invariant: no `cfg(unix)` seam, no
/// `/proc` reads, no `libc::kill`.
fn pid_is_alive(pid: u32) -> bool {
    use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};
    let spid = Pid::from_u32(pid);
    let Ok(mut sys) = System::new() else {
        // Unknown counts as alive: the sweep must never remove a live merge.
        return true;
    };
    sys.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[spid]),
        false,
        ProcessRefreshKind::nothing(),
    );
    sys.process(spid).is_some()
}

/// Sweep `_merge_tmp.<pid>.<seq>` siblings whose embedded pid is no longer
/// alive, plus a best-effort `git worktree prune`. Runs on entry to
/// `squash_merge`, before creating this call's own temp worktree.
///
/// A sibling name that doesn't parse as `<PREFIX><pid>.<seq>` is left alone —
/// conservative by design: an unparseable name is more likely a future naming
/// change we don't understand than a safe-to-delete leftover, and the cost of
/// under-sweeping (a stray dir) is far lower than the cost of over-sweeping
/// (deleting a live concurrent merge).
fn sweep_stale_merge_worktrees(repo_path: &Path, nergal_worktrees_dir: &Path) {
    let Ok(entries) = std::fs::read_dir(nergal_worktrees_dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        let Some(rest) = name.strip_prefix(MERGE_TMP_PREFIX) else {
            continue;
        };
        let Some(pid_str) = rest.split('.').next() else {
            continue;
        };
        let Ok(pid) = pid_str.parse::<u32>() else {
            continue; // malformed — leave it, conservative
        };
        if pid_is_alive(pid) {
            continue; // owned by a concurrent in-flight merge — never touch
        }

        let stale_path = entry.path();
        let _ = git()
            .args(["worktree", "remove", "--force"])
            .arg(&stale_path)
            .current_dir(repo_path)
            .output();
        let _ = std::fs::remove_dir_all(&stale_path);
    }
    let _ = git()
        .args(["worktree", "prune"])
        .current_dir(repo_path)
        .output();
}

/// RAII guard that force-removes this call's temp merge worktree on drop,
/// regardless of which exit path `squash_merge` takes (success, conflict,
/// commit failure, ref-update failure). Replaces the ~5 manual cleanup calls
/// that used to be duplicated across every early return.
struct MergeWorktreeGuard {
    repo_path: PathBuf,
    tmp_dir: PathBuf,
}

impl Drop for MergeWorktreeGuard {
    fn drop(&mut self) {
        let _ = git()
            .args(["worktree", "remove", "--force"])
            .arg(&self.tmp_dir)
            .current_dir(&self.repo_path)
            .output();
        // Best-effort: `worktree remove` already deletes the dir on success;
        // this catches the case where it refused (e.g. dirty submodule) so no
        // `_merge_tmp.*` residue survives this call.
        let _ = std::fs::remove_dir_all(&self.tmp_dir);
    }
}

/// Squash-merge `source` branch into `target` branch with a single commit message.
///
/// Uses a temporary detached worktree so the main repo directory is NEVER touched.
/// This prevents disrupting Vite/HMR or the running app. The temp worktree lives
/// at a per-call unique path (see `derive_merge_tmp_dir`) so concurrent merges
/// into the same repo cannot interleave or delete each other's in-progress work.
pub fn squash_merge(repo_path: &Path, source: &str, target: &str, message: &str) -> Result<()> {
    let nergal_worktrees_dir = repo_path.join(".worktrees").join("nergal");
    sweep_stale_merge_worktrees(repo_path, &nergal_worktrees_dir);

    let tmp_dir = derive_merge_tmp_dir(repo_path);
    let _guard = MergeWorktreeGuard {
        repo_path: repo_path.to_path_buf(),
        tmp_dir: tmp_dir.clone(),
    };

    // Create temp worktree detached at target branch tip
    let add = git()
        .args(["worktree", "add", "--detach"])
        .arg(&tmp_dir)
        .arg(target)
        .current_dir(repo_path)
        .output()
        .context("failed to create temp merge worktree")?;

    if !add.status.success() {
        let stderr = String::from_utf8_lossy(&add.stderr);
        anyhow::bail!("failed to create merge worktree: {stderr}");
    }

    // Squash merge in the temp worktree
    let merge = git()
        .args(["merge", "--squash", source])
        .current_dir(&tmp_dir)
        .output()
        .context("failed to squash merge")?;

    if !merge.status.success() {
        let stderr = String::from_utf8_lossy(&merge.stderr);
        let stdout = String::from_utf8_lossy(&merge.stdout);
        let detail = if stderr.trim().is_empty() {
            stdout
        } else {
            stderr
        };
        let _ = git()
            .args(["merge", "--abort"])
            .current_dir(&tmp_dir)
            .output();
        anyhow::bail!("conflict:{detail}");
    }

    // Commit in the temp worktree (detached HEAD)
    let commit = git()
        .args(["commit", "-m", message])
        .current_dir(&tmp_dir)
        .output()
        .context("failed to commit squash merge")?;

    if !commit.status.success() {
        let stderr = String::from_utf8_lossy(&commit.stderr);
        let stdout = String::from_utf8_lossy(&commit.stdout);
        // "nothing to commit" can appear in stdout or stderr
        if stderr.contains("nothing to commit") || stdout.contains("nothing to commit") {
            return Ok(());
        }
        let detail = if stderr.trim().is_empty() {
            stdout
        } else {
            stderr
        };
        anyhow::bail!("commit failed: {detail}");
    }

    // Get the new commit hash from the detached HEAD
    let rev = git()
        .args(["rev-parse", "HEAD"])
        .current_dir(&tmp_dir)
        .output()
        .context("failed to get merge commit hash")?;
    let merge_commit = String::from_utf8_lossy(&rev.stdout).trim().to_string();

    // Fast-forward the target branch ref to include the merge commit
    let update = git()
        .args(["update-ref", &format!("refs/heads/{target}"), &merge_commit])
        .current_dir(repo_path)
        .output()
        .context("failed to update target branch ref")?;

    if !update.status.success() {
        let stderr = String::from_utf8_lossy(&update.stderr);
        anyhow::bail!("failed to update {target} ref: {stderr}");
    }

    Ok(())
}

/// Set on a branch outside `nergal/` that Nergal opened but did not create. `git branch -m`
/// carries it.
pub(crate) fn keep_mark_key(branch: &str) -> String {
    format!("branch.{branch}.nergalKeep")
}

/// Only git's answer "key absent" (exit 1) means unmarked, so a config git cannot read keeps
/// the branch.
fn is_marked_kept(repo_path: &Path, branch: &str) -> bool {
    git()
        .args(["config", "--get", &keep_mark_key(branch)])
        .current_dir(repo_path)
        .output()
        .map_or(true, |out| out.status.code() != Some(1))
}

pub(crate) fn not_created_by_nergal(branch: &str) -> String {
    format!("Branch {branch} kept: Nergal did not create it")
}

/// Delete a local git branch forcefully.
pub fn delete_branch(repo_path: &Path, branch: &str) -> Result<()> {
    if is_marked_kept(repo_path, branch) {
        anyhow::bail!(not_created_by_nergal(branch));
    }

    let output = git()
        .args(["branch", "-D", branch])
        .current_dir(repo_path)
        .output()
        .context("failed to delete branch")?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        anyhow::bail!("git branch -D failed: {stderr}");
    }

    Ok(())
}

#[derive(Debug, PartialEq, Eq)]
pub enum BranchState {
    Exists { sha: String },
    Missing,
    Unknown,
}

#[derive(Debug, PartialEq, Eq)]
pub enum KeptReason {
    InUse,
    Unshared,
    Unchecked,
    RecordFailed { path: PathBuf },
    Moved,
    NotCreatedByNergal,
}

#[derive(Debug, PartialEq, Eq)]
pub enum BranchOutcome {
    Deleted { sha: String },
    Kept { reason: KeptReason },
    Missing,
}

pub fn branch_state(repo_path: &Path, branch: &str) -> BranchState {
    let full_ref = format!("refs/heads/{branch}");
    let Ok(status) = git()
        .args(["show-ref", "--verify", "--quiet", &full_ref])
        .current_dir(repo_path)
        .status()
    else {
        return BranchState::Unknown;
    };
    match status.code() {
        Some(0) => {}
        Some(1) => return BranchState::Missing,
        _ => return BranchState::Unknown,
    }
    let is_symref = git()
        .args(["symbolic-ref", "-q", &full_ref])
        .current_dir(repo_path)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(true);
    if is_symref {
        return BranchState::Unknown;
    }
    match git_stdout(repo_path, &["rev-parse", &full_ref]) {
        Some(sha) if !sha.is_empty() => BranchState::Exists { sha },
        _ => BranchState::Unknown,
    }
}

fn git_stdout(repo_path: &Path, args: &[&str]) -> Option<String> {
    let out = git().args(args).current_dir(repo_path).output().ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// `git branch -D` refuses a branch that is checked out or mid-rebase/bisect,
/// but `update-ref -d` does not, so those states are checked explicitly. A git
/// failure counts as in use: the caller keeps the branch.
pub fn branch_checked_out(repo_path: &Path, branch: &str) -> bool {
    let Some(listing) = git_stdout(repo_path, &["worktree", "list", "--porcelain"]) else {
        return true;
    };
    let wanted = format!("branch refs/heads/{branch}");
    if listing.lines().any(|l| l.trim_end() == wanted) {
        return true;
    }
    branch_mid_operation(repo_path, branch)
}

/// Rebase/bisect state lives in git-dir files that `worktree list` does not
/// report. A git failure counts as mid-operation so callers keep the branch.
pub(crate) fn branch_mid_operation(repo_path: &Path, branch: &str) -> bool {
    mid_operation_where(repo_path, branch, |_| true)
}

/// `counts` picks which linked worktrees' state is read; it gets their git-dir.
pub(crate) fn mid_operation_where(
    repo_path: &Path,
    branch: &str,
    counts: impl Fn(&Path) -> bool,
) -> bool {
    let resolve = |p: String| {
        let p = PathBuf::from(p);
        if p.is_absolute() {
            p
        } else {
            repo_path.join(p)
        }
    };
    let Some(git_dir) = git_stdout(repo_path, &["rev-parse", "--git-dir"]).map(resolve) else {
        return true;
    };
    let Some(common_dir) = git_stdout(repo_path, &["rev-parse", "--git-common-dir"]).map(resolve)
    else {
        return true;
    };

    let mut dirs = vec![git_dir, common_dir.clone()];
    if let Ok(entries) = std::fs::read_dir(common_dir.join("worktrees")) {
        dirs.extend(
            entries
                .flatten()
                .map(|e| e.path())
                .filter(|dir| counts(dir)),
        );
    }
    dirs.iter().any(|dir| dir_mid_operation(dir, branch))
}

pub(crate) fn dir_mid_operation(git_dir: &Path, branch: &str) -> bool {
    let full_ref = format!("refs/heads/{branch}");
    let read = |rel: &str| {
        std::fs::read_to_string(git_dir.join(rel))
            .map(|s| s.trim().to_string())
            .ok()
    };
    read("rebase-merge/head-name").as_deref() == Some(full_ref.as_str())
        || read("rebase-apply/head-name").as_deref() == Some(full_ref.as_str())
        || read("BISECT_START").as_deref() == Some(branch)
}

pub fn branch_is_safe_to_drop(repo_path: &Path, sha: &str, target: Option<&str>) -> bool {
    let target_ref = target.map_or_else(|| "HEAD".to_string(), |t| format!("refs/heads/{t}"));
    let Ok(out) = git()
        .args(["rev-list", sha, "--not", "--remotes", &target_ref, "--"])
        .current_dir(repo_path)
        .output()
    else {
        return false;
    };
    out.status.success() && out.stdout.iter().all(u8::is_ascii_whitespace)
}

fn rfc3339_utc(epoch_secs: u64) -> String {
    let days = (epoch_secs / 86_400) as i64;
    let rem = epoch_secs % 86_400;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rem / 3_600,
        rem % 3_600 / 60,
        rem % 60
    )
}

pub fn record_deleted_branch(
    record: &Path,
    repo_path: &Path,
    branch: &str,
    sha: &str,
) -> std::io::Result<()> {
    use std::io::Write;
    if let Some(parent) = record.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(record)?;
    writeln!(
        file,
        "{}\t{}\t{branch}\t{sha}",
        rfc3339_utc(now),
        repo_path.display()
    )?;
    file.sync_all()
}

pub fn delete_branch_if_at(repo_path: &Path, branch: &str, sha: &str) -> bool {
    git()
        .args([
            "update-ref",
            "--no-deref",
            "-d",
            &format!("refs/heads/{branch}"),
            sha,
        ])
        .current_dir(repo_path)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

pub enum DropPolicy<'a> {
    RequireSafe { target: Option<&'a str> },
    Unconditional,
}

pub fn drop_session_branch(
    repo_path: &Path,
    branch: &str,
    target: Option<&str>,
    record: &Path,
) -> BranchOutcome {
    drop_branch(
        repo_path,
        branch,
        None,
        DropPolicy::RequireSafe { target },
        record,
    )
}

/// Whether a branch may be deleted, and at which commit. The delete preview asks the same
/// question with its own `in_use`, so a new reason to keep a branch belongs here.
pub fn droppable_tip(
    repo_path: &Path,
    branch: &str,
    expected_sha: Option<&str>,
    policy: &DropPolicy<'_>,
    in_use: impl FnOnce() -> bool,
) -> std::result::Result<String, BranchOutcome> {
    let kept = |reason| Err(BranchOutcome::Kept { reason });
    let sha = match branch_state(repo_path, branch) {
        BranchState::Missing => return Err(BranchOutcome::Missing),
        BranchState::Unknown => return kept(KeptReason::Unchecked),
        BranchState::Exists { sha } => sha,
    };
    if expected_sha.is_some_and(|expected| expected != sha) {
        return kept(KeptReason::Moved);
    }
    if in_use() {
        return kept(KeptReason::InUse);
    }
    if let DropPolicy::RequireSafe { target } = *policy {
        if is_marked_kept(repo_path, branch) {
            return kept(KeptReason::NotCreatedByNergal);
        }
        if !branch_is_safe_to_drop(repo_path, &sha, target) {
            return kept(KeptReason::Unshared);
        }
    }
    Ok(sha)
}

/// `branch_checked_out` for a preview: the worktrees in `going` will be gone. A git failure
/// counts as in use. A rebase in progress is not looked at.
pub fn branch_checked_out_outside(repo_path: &Path, branch: &str, going: &[PathBuf]) -> bool {
    let Some(listing) = git_stdout(repo_path, &["worktree", "list", "--porcelain"]) else {
        return true;
    };
    let wanted = format!("branch refs/heads/{branch}");
    let going: Vec<PathBuf> = going.iter().map(|p| resolved(p)).collect();
    listing.split("\n\n").any(|entry| {
        entry.lines().any(|line| line == wanted)
            && !entry
                .lines()
                .find_map(|line| line.strip_prefix("worktree "))
                .is_some_and(|path| going.contains(&resolved(Path::new(path))))
    })
}

/// `canonicalize` for a path whose tail may be gone.
pub(crate) fn resolved(path: &Path) -> PathBuf {
    path.ancestors()
        .find_map(|ancestor| {
            let real = ancestor.canonicalize().ok()?;
            Some(real.join(path.strip_prefix(ancestor).ok()?))
        })
        .unwrap_or_else(|| path.to_path_buf())
}

pub fn drop_branch(
    repo_path: &Path,
    branch: &str,
    expected_sha: Option<&str>,
    policy: DropPolicy<'_>,
    record: &Path,
) -> BranchOutcome {
    let kept = |reason| BranchOutcome::Kept { reason };
    let in_use = || branch_checked_out(repo_path, branch);
    let sha = match droppable_tip(repo_path, branch, expected_sha, &policy, in_use) {
        Ok(sha) => sha,
        Err(outcome) => return outcome,
    };
    if let Err(e) = record_deleted_branch(record, repo_path, branch, &sha) {
        tracing::warn!(error = %e, record = %record.display(), "could not write the deleted-branch record");
        return kept(KeptReason::RecordFailed {
            path: record.to_path_buf(),
        });
    }
    if branch_checked_out(repo_path, branch) {
        return kept(KeptReason::InUse);
    }
    if !delete_branch_if_at(repo_path, branch, &sha) {
        return kept(KeptReason::Moved);
    }
    tracing::info!(branch, sha = %sha, repo = %repo_path.display(), "deleted session branch");
    BranchOutcome::Deleted { sha }
}

pub fn worktree_pending_delete(worktree_path: &Path) -> bool {
    let dot_git = worktree_path.join(".git");
    let Ok(meta) = std::fs::metadata(&dot_git) else {
        return true;
    };
    if meta.is_dir() {
        return false;
    }
    let Ok(content) = std::fs::read_to_string(&dot_git) else {
        return true;
    };
    let Some(target) = content
        .lines()
        .find_map(|line| line.strip_prefix("gitdir:"))
        .map(str::trim)
        .filter(|t| !t.is_empty())
    else {
        return true;
    };
    !worktree_path.join(target).join("HEAD").is_file()
}

/// Check if the worktree branch has commits ahead of main_branch.
pub fn has_commits_ahead(worktree_path: &Path, main_branch: &str) -> Result<bool> {
    let range = format!("{main_branch}..HEAD");
    let output = git()
        .args(["log", &range, "--oneline"])
        .current_dir(worktree_path)
        .output()
        .context("failed to check commits ahead")?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        anyhow::bail!("git log failed: {stderr}");
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    Ok(!stdout.trim().is_empty())
}

/// Count how many commits the current branch is ahead of `main_branch`.
pub fn commits_ahead_count(worktree_path: &Path, main_branch: &str) -> Result<u32> {
    let range = format!("{main_branch}..HEAD");
    let output = git()
        .args(["rev-list", "--count", &range])
        .current_dir(worktree_path)
        .output()
        .context("failed to count commits ahead")?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        anyhow::bail!("git rev-list --count failed: {stderr}");
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let count: u32 = stdout.trim().parse().unwrap_or(0);
    Ok(count)
}

/// Get the current branch name for a path.
pub fn current_branch(path: &Path) -> Result<String> {
    let output = git()
        .args(["rev-parse", "--abbrev-ref", "HEAD"])
        .current_dir(path)
        .output()
        .context("failed to get current branch")?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        anyhow::bail!("git rev-parse --abbrev-ref HEAD failed: {stderr}");
    }

    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

/// Check if a worktree has uncommitted changes.
#[allow(dead_code)]
pub fn is_worktree_dirty(path: &Path) -> Result<bool> {
    let output = git()
        .args(["status", "--porcelain"])
        .current_dir(path)
        .output()
        .context("failed to check worktree status")?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        anyhow::bail!("git status failed: {stderr}");
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    Ok(!stdout.trim().is_empty())
}

/// Create a git worktree at `<repo>/.worktrees/nergal/<slug>/` with branch `nergal/<slug>`.
///
/// If the branch already exists, reuses it. If the worktree directory already exists, returns it.
/// Returns the absolute path to the created worktree directory.
pub fn create_worktree(repo_path: &Path, slug: &str) -> Result<PathBuf> {
    let worktree_path = repo_path.join(".worktrees").join("nergal").join(slug);
    let branch_name = format!("nergal/{slug}");

    // Already exists on disk — reuse
    if worktree_path.exists() {
        return Ok(worktree_path);
    }

    // Try creating with new branch first
    let new_branch = [
        "-b".as_ref(),
        branch_name.as_ref(),
        worktree_path.as_os_str(),
    ];
    let output = add_session_worktree(repo_path, &worktree_path, &new_branch, || Ok(()))?;

    if output.status.success() {
        return Ok(worktree_path);
    }

    // Branch might already exist — try without -b
    let same_branch = [worktree_path.as_os_str(), branch_name.as_ref()];
    let output2 = add_session_worktree(repo_path, &worktree_path, &same_branch, || Ok(()))?;

    if output2.status.success() {
        return Ok(worktree_path);
    }

    let stderr = String::from_utf8_lossy(&output2.stderr);
    anyhow::bail!("git worktree add failed: {stderr}");
}

/// Every session worktree is made here, so no path can miss the `.worktreeinclude` copy. The
/// copy follows `check`, so a rejected worktree gets no files.
fn add_session_worktree(
    repo: &Path,
    worktree: &Path,
    args: &[&std::ffi::OsStr],
    check: impl FnOnce() -> Result<()>,
) -> Result<std::process::Output> {
    let output = git()
        .args(["worktree", "add"])
        .args(args)
        .current_dir(repo)
        .output()
        .context("failed to execute git worktree add")?;
    if output.status.success() {
        check()?;
        include::copy_into_new_worktree(repo, worktree);
    }
    Ok(output)
}

/// Remove a git worktree forcefully. When `git worktree remove` refuses
/// (already-deleted dir, locked worktree, dirty submodule), fall back to
/// deleting the directory and pruning the stale registration — otherwise
/// the entry lingers in `git worktree list` forever.
pub fn remove_worktree(repo_path: &Path, worktree_path: &Path) -> Result<()> {
    remove_worktree_plain(repo_path, worktree_path)
}

fn remove_worktree_plain(repo_path: &Path, worktree_path: &Path) -> Result<()> {
    let output = git()
        .args(["worktree", "remove", "--force"])
        .arg(worktree_path)
        .current_dir(repo_path)
        .output()
        .context("failed to execute git worktree remove")?;

    if output.status.success() {
        return Ok(());
    }
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();

    let dir_removal = if worktree_path.exists() {
        std::fs::remove_dir_all(worktree_path)
    } else {
        Ok(())
    };
    let prune = git()
        .args(["worktree", "prune"])
        .current_dir(repo_path)
        .output()
        .context("failed to execute git worktree prune")?;
    if let Err(e) = dir_removal {
        let remedy = permission_remedy(&e, worktree_path);
        anyhow::bail!(
            "could not remove worktree dir {}: {e}{remedy}",
            worktree_path.display()
        );
    }
    if !prune.status.success() {
        let prune_err = String::from_utf8_lossy(&prune.stderr);
        anyhow::bail!("git worktree remove failed ({stderr}); prune also failed: {prune_err}");
    }
    Ok(())
}

/// Containers writing through a bind mount as root (BUG-42) leave files the
/// user cannot delete; spell out the manual step instead of a bare EACCES.
fn permission_remedy(e: &std::io::Error, worktree_path: &Path) -> String {
    if e.kind() == std::io::ErrorKind::PermissionDenied {
        format!(
            ". Some files are owned by another user (often root, from a Docker bind mount); remove them with `sudo rm -rf {}`",
            shell_quote(&worktree_path.to_string_lossy())
        )
    } else {
        String::new()
    }
}

pub(crate) fn shell_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', r"'\''"))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub enum ReclaimIssue {
    GuardRejected,
    InProgress,
    DockerNotFound,
    DockerUnsupported,
    DockerFailed,
    Ineffective,
}

#[derive(Debug)]
pub struct ReclaimFailure {
    #[cfg_attr(not(test), allow(dead_code))]
    pub issue: ReclaimIssue,
    pub message: String,
}

impl std::fmt::Display for ReclaimFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for ReclaimFailure {}

pub fn is_reclaim_failure(err: &anyhow::Error) -> bool {
    err.downcast_ref::<ReclaimFailure>().is_some()
}

pub mod include;
pub mod local_branches;
pub mod loss;
pub mod remote_branch;

#[cfg(target_os = "linux")]
mod reclaim;
#[cfg(target_os = "linux")]
pub use reclaim::*;

#[cfg(not(target_os = "linux"))]
#[derive(Default)]
pub struct DockerReclaimer;

#[cfg(not(target_os = "linux"))]
impl DockerReclaimer {
    pub fn new() -> Self {
        Self
    }
}

/// User-initiated removal that also unblocks root-owned directories left by
/// containers. Rollbacks keep `remove_worktree`.
#[cfg(target_os = "linux")]
pub fn remove_worktree_reclaiming(
    repo_path: &Path,
    worktree_path: &Path,
    reclaimer: &DockerReclaimer,
) -> Result<()> {
    reclaim::remove_worktree_snapshotting(
        repo_path,
        worktree_path,
        Some(reclaimer),
        reclaim::reclaim_snapshot,
    )
}

#[cfg(not(target_os = "linux"))]
pub fn remove_worktree_reclaiming(
    repo_path: &Path,
    worktree_path: &Path,
    _reclaimer: &DockerReclaimer,
) -> Result<()> {
    remove_worktree(repo_path, worktree_path)
}

/// The unified diff of one file against HEAD.
pub struct SessionFileDiff {
    pub text: String,
    /// The file is tracked and has no changes, so `text` is its whole content.
    pub unchanged: bool,
}

// `diff.mnemonicPrefix` and `diff.noprefix` give a staged new file another
// header than an untracked one, which would end its viewed mark.
const FIXED_DIFF_PREFIXES: [&str; 4] = [
    "-c",
    "diff.mnemonicPrefix=false",
    "-c",
    "diff.noprefix=false",
];

#[cfg(test)]
pub fn file_diff(cwd: &Path, file_path: &str) -> Result<String> {
    Ok(session_file_diff(cwd, file_path)?.text)
}

/// Get the unified diff for a single file against HEAD.
///
/// For tracked files, runs `git diff HEAD -- <relative_path>`.
/// For untracked/new files, runs `git diff --no-index /dev/null <relative_path>`.
/// Converts absolute paths to cwd-relative so git output stays clean.
pub fn session_file_diff(cwd: &Path, file_path: &str) -> Result<SessionFileDiff> {
    let rel_path = Path::new(file_path)
        .strip_prefix(cwd)
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|_| file_path.to_string());

    let output = git()
        .args(FIXED_DIFF_PREFIXES)
        // An open diff is read again in the background, where a lock could make a commit fail.
        .args(["--no-optional-locks", "--literal-pathspecs"])
        .args(["diff", "HEAD", "--", &rel_path])
        .current_dir(cwd)
        .output()
        .context("failed to execute git diff")?;

    let stdout = String::from_utf8_lossy(&output.stdout);

    if !stdout.trim().is_empty() {
        let renamed = if is_new_file_diff(&stdout) {
            staged_rename_diff(cwd, &rel_path)?
        } else {
            None
        };
        return Ok(SessionFileDiff {
            text: renamed.unwrap_or_else(|| stdout.into_owned()),
            unchanged: false,
        });
    }
    // Without a first commit this diff fails, and a staged file is still new.
    let same_as_head = output.status.success();

    // Might be untracked — try --no-index against /dev/null
    let abs_path = if Path::new(file_path).is_absolute() {
        PathBuf::from(file_path)
    } else {
        cwd.join(file_path)
    };

    if !abs_path.exists() {
        return Ok(SessionFileDiff {
            text: String::new(),
            unchanged: false,
        });
    }

    let output = git()
        .args(FIXED_DIFF_PREFIXES)
        .args(["diff", "--no-index", "--", "/dev/null", &rel_path])
        .current_dir(cwd)
        .output()
        .context("failed to execute git diff --no-index")?;

    // --no-index returns exit code 1 when there are differences (not an error)
    Ok(SessionFileDiff {
        text: String::from_utf8_lossy(&output.stdout).into_owned(),
        unchanged: same_as_head && is_tracked(cwd, &rel_path)?,
    })
}

fn diff_header(text: &str) -> impl Iterator<Item = &str> {
    text.lines().take_while(|line| !line.starts_with("@@"))
}

fn is_new_file_diff(text: &str) -> bool {
    diff_header(text).any(|line| line.starts_with("new file mode"))
}

/// The diff of a staged rename against its old path. Git reports a rename only
/// when both paths are in the pathspec. None when the file is not a rename, or
/// when nothing of the old content is left and git gives two diffs.
fn staged_rename_diff(cwd: &Path, rel_path: &str) -> Result<Option<String>> {
    let Some(old_path) = staged_rename_source(cwd, rel_path)? else {
        return Ok(None);
    };
    let output = git()
        .args(FIXED_DIFF_PREFIXES)
        .args(["-c", "core.quotePath=false", "--literal-pathspecs"])
        // The lowest threshold: edits after the rename must not split the pair.
        .args(["diff", "HEAD", "-M1%", "--", &old_path, rel_path])
        .current_dir(cwd)
        .output()
        .context("failed to execute git diff of a rename")?;
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    let is_rename = diff_header(&text).any(|line| line.starts_with("rename from "));
    Ok(is_rename.then_some(text))
}

fn is_tracked(cwd: &Path, rel_path: &str) -> Result<bool> {
    let output = git()
        .args(["--literal-pathspecs", "ls-files", "--error-unmatch", "--"])
        .arg(rel_path)
        .current_dir(cwd)
        .output()
        .context("failed to execute git ls-files")?;
    Ok(output.status.success())
}

/// Lines added/removed stats from `git diff --shortstat`.
pub struct DiffShortstat {
    pub lines_added: u32,
    pub lines_removed: u32,
}

/// Get total lines added/removed in the working tree compared to HEAD.
pub fn diff_shortstat(cwd: &Path) -> Result<DiffShortstat> {
    let output = git()
        .args(["diff", "HEAD", "--shortstat"])
        .current_dir(cwd)
        .output()
        .context("failed to execute git diff --shortstat")?;

    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut added = 0u32;
    let mut removed = 0u32;

    // Format: " 5 files changed, 124 insertions(+), 13 deletions(-)"
    for part in stdout.split(',') {
        let part = part.trim();
        if part.contains("insertion") {
            if let Some(n) = part.split_whitespace().next().and_then(|s| s.parse().ok()) {
                added = n;
            }
        } else if part.contains("deletion")
            && let Some(n) = part.split_whitespace().next().and_then(|s| s.parse().ok())
        {
            removed = n;
        }
    }

    Ok(DiffShortstat {
        lines_added: added,
        lines_removed: removed,
    })
}

/// A file changed in the working tree, as reported by `git status`.
#[derive(Clone, serde::Serialize)]
pub struct ChangedFile {
    pub path: String,
    pub status: String,
    /// The path before a rename.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub old_path: Option<String>,
    #[serde(skip)]
    untracked: bool,
}

/// The fields of a `-z` listing. Without `-z` git quotes a name that has a tab,
/// a quote or a non-ASCII character, and that name then matches no file.
fn nul_fields(stdout: &[u8]) -> impl Iterator<Item = String> + '_ {
    stdout
        .split(|b| *b == 0)
        .filter(|field| !field.is_empty())
        .map(|field| String::from_utf8_lossy(field).into_owned())
}

/// List files changed in the working tree compared to HEAD.
///
/// An untracked folder comes as its files. A nested repository, such as a worktree
/// inside this one, still comes as `dir/`; it has no diff, so it is left out.
/// Over `MAX_UNTRACKED` files, such as dependencies before they are ignored, the
/// folders come as `dir/` instead.
pub fn changed_files(cwd: &Path) -> Result<Vec<ChangedFile>> {
    let is_folder = |file: &ChangedFile| file.path.ends_with('/');
    let mut files = status_files(cwd, "all")?;
    files.retain(|file| !is_folder(file));
    if files.iter().filter(|file| file.untracked).count() <= MAX_UNTRACKED {
        return Ok(files);
    }
    let mut folded = status_files(cwd, "normal")?;
    // A folder with nothing but nested repositories has no file in the full list.
    folded.retain(|entry| {
        !is_folder(entry) || files.iter().any(|file| file.path.starts_with(&entry.path))
    });
    Ok(folded)
}

const MAX_UNTRACKED: usize = 500;

fn status_files(cwd: &Path, untracked: &str) -> Result<Vec<ChangedFile>> {
    let output = git()
        // This runs in the background: the index lock could make a commit of the agent fail.
        .args(["--no-optional-locks", "status", "--porcelain", "-z"])
        .arg(format!("--untracked-files={untracked}"))
        .current_dir(cwd)
        .output()
        .context("failed to execute git status")?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        anyhow::bail!("git status failed: {stderr}");
    }

    // Return absolute paths to match hook event paths
    let absolute = |rel: &str| cwd.join(rel).to_string_lossy().into_owned();
    let mut files = Vec::new();
    let mut fields = nul_fields(&output.stdout);

    while let Some(record) = fields.next() {
        let (Some(xy), Some(rel_path)) = (record.get(..2), record.get(3..)) else {
            continue;
        };
        // The new path comes first here, unlike in `git diff --name-status -z`.
        let source = if xy.contains(['R', 'C']) {
            fields.next()
        } else {
            None
        };
        let renamed = xy.contains('R');
        let status = match xy.trim() {
            _ if renamed => "Rename",
            _ if xy.contains('C') => "Create",
            "A" | "??" => "Create",
            "D" => "Delete",
            _ => "Edit",
        };

        files.push(ChangedFile {
            path: absolute(rel_path),
            status: status.to_string(),
            old_path: source.filter(|_| renamed).map(|old| absolute(&old)),
            untracked: xy == "??",
        });
    }

    Ok(files)
}

fn parse_name_status(stdout: &[u8]) -> Vec<ChangedFile> {
    let mut files = Vec::new();
    let mut fields = nul_fields(stdout);
    while let Some(code) = fields.next() {
        // A rename and a copy carry a score (`R100`) and two paths, old then new.
        let source = if code.starts_with(['R', 'C']) {
            fields.next()
        } else {
            None
        };
        let Some(path) = fields.next() else { break };
        let status = match code.chars().next() {
            Some('A' | 'C') => "Create",
            Some('D') => "Delete",
            Some('R') => "Rename",
            _ => "Edit",
        };
        files.push(ChangedFile {
            path,
            status: status.to_string(),
            old_path: source.filter(|_| status == "Rename"),
            untracked: false,
        });
    }
    files
}

/// List staged files via `git diff --cached --name-status`.
pub fn staged_files(cwd: &Path) -> Result<Vec<ChangedFile>> {
    let output = git()
        .args(["diff", "--cached", "--name-status", "-z"])
        .current_dir(cwd)
        .output()
        .context("failed to execute git diff --cached")?;
    Ok(parse_name_status(&output.stdout))
}

/// The old path of a file whose rename is staged.
fn staged_rename_source(cwd: &Path, rel_path: &str) -> Result<Option<String>> {
    let output = git()
        .args(["diff", "--cached", "--name-status", "-z", "--relative"])
        .current_dir(cwd)
        .output()
        .context("failed to execute git diff --cached")?;
    Ok(parse_name_status(&output.stdout)
        .into_iter()
        .find(|file| file.path == rel_path)
        .and_then(|file| file.old_path))
}

/// List unstaged (modified tracked) files via `git diff --name-status`.
pub fn unstaged_files(cwd: &Path) -> Result<Vec<ChangedFile>> {
    let output = git()
        // Each side of a rename is staged on its own, so each one needs a row.
        .args(["diff", "--name-status", "-z", "--no-renames"])
        .current_dir(cwd)
        .output()
        .context("failed to execute git diff")?;
    Ok(parse_name_status(&output.stdout))
}

/// List untracked files via `git ls-files --others --exclude-standard`.
pub fn untracked_files(cwd: &Path) -> Result<Vec<String>> {
    let output = git()
        .args(["ls-files", "--others", "--exclude-standard", "-z"])
        .current_dir(cwd)
        .output()
        .context("failed to execute git ls-files")?;
    Ok(nul_fields(&output.stdout).collect())
}

/// Rename the current branch in place. Local-only by design: the remote
/// branch (and any open PR) keeps its name; the next push re-links via -u.
pub fn rename_current_branch(cwd: &Path, new_name: &str) -> Result<()> {
    let output = git()
        .args(["branch", "-m", "--", new_name])
        .current_dir(cwd)
        .output()
        .context("failed to execute git branch -m")?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        anyhow::bail!("git branch -m failed: {stderr}");
    }
    Ok(())
}

/// Stage a single file.
///
/// `path` is caller-supplied, so it is vetted through
/// `fs_guard::resolve_within_base` before touching git (same convention as
/// `file_conflict_versions`) — `git` bounds traversal on its own in practice,
/// this is defense-in-depth consistency, not a live vuln fix.
///
/// Because the guard canonicalizes the leaf, a tracked symlink pointing outside
/// the worktree is fail-closed rejected, and one pointing inside stages its
/// resolved target (not the link entry). Uncommon for the git-panel use case
/// and identical to `file_conflict_versions`; accepted over byte-parity.
pub fn stage_file(cwd: &Path, path: &str) -> Result<()> {
    let safe = crate::fs_guard::resolve_within_base(cwd, path).map_err(|e| anyhow::anyhow!(e))?;
    let output = git()
        .args(["--literal-pathspecs", "add", "--"])
        .arg(&safe)
        .current_dir(cwd)
        .output()
        .context("failed to execute git add")?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        anyhow::bail!("git add failed: {stderr}");
    }
    Ok(())
}

/// Unstage a single file. See `stage_file` for the path-vetting rationale.
/// A staged rename is unstaged whole: its new path alone would leave the
/// deletion of the old one in the index.
pub fn unstage_file(cwd: &Path, path: &str) -> Result<()> {
    let vet = |path: &str| {
        crate::fs_guard::resolve_within_base(cwd, path).map_err(|e| anyhow::anyhow!(e))
    };
    let safe = vet(path)?;
    let given = Path::new(path);
    let rel_path = given.strip_prefix(cwd).unwrap_or(given).to_string_lossy();
    let old_path = staged_rename_source(cwd, &rel_path)?
        .map(|old| vet(&old))
        .transpose()?;
    let output = git()
        .args(["--literal-pathspecs", "restore", "--staged", "--"])
        .arg(&safe)
        .args(old_path)
        .current_dir(cwd)
        .output()
        .context("failed to execute git restore --staged")?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        anyhow::bail!("git restore --staged failed: {stderr}");
    }
    Ok(())
}

/// Stage all changes.
pub fn stage_all(cwd: &Path) -> Result<()> {
    let output = git()
        .args(["add", "-A"])
        .current_dir(cwd)
        .output()
        .context("failed to execute git add -A")?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        anyhow::bail!("git add -A failed: {stderr}");
    }
    Ok(())
}

/// Unstage all staged changes.
pub fn unstage_all(cwd: &Path) -> Result<()> {
    let output = git()
        .args(["reset", "HEAD"])
        .current_dir(cwd)
        .output()
        .context("failed to execute git reset HEAD")?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        anyhow::bail!("git reset HEAD failed: {stderr}");
    }
    Ok(())
}

/// Commit staged changes with a message. Returns the short commit hash.
pub fn commit(cwd: &Path, message: &str) -> Result<String> {
    let output = git()
        .args(["commit", "-m", message])
        .current_dir(cwd)
        .output()
        .context("failed to execute git commit")?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout_str = String::from_utf8_lossy(&output.stdout);
        let detail = if stderr.trim().is_empty() {
            stdout_str
        } else {
            stderr
        };
        anyhow::bail!("{detail}");
    }
    let rev = git()
        .args(["rev-parse", "--short", "HEAD"])
        .current_dir(cwd)
        .output()
        .context("failed to get commit hash")?;
    Ok(String::from_utf8_lossy(&rev.stdout).trim().to_string())
}

/// A single commit entry from the log.
#[derive(Clone, serde::Serialize)]
pub struct CommitEntry {
    pub hash: String,
    pub message: String,
}

/// Get recent commits via `git log --oneline`.
/// If `range` is provided (e.g. "main..HEAD"), only shows commits in that range.
pub fn recent_commits(cwd: &Path, count: u32, range: Option<&str>) -> Result<Vec<CommitEntry>> {
    let mut args = vec!["log", "--oneline"];
    let count_str = format!("-{count}");
    args.push(&count_str);
    let range_owned;
    if let Some(r) = range {
        range_owned = r.to_string();
        args.push(&range_owned);
    }

    let output = git()
        .args(&args)
        .current_dir(cwd)
        .output()
        .context("failed to execute git log")?;

    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut entries = Vec::new();
    for line in stdout.lines() {
        if let Some((hash, message)) = line.split_once(' ') {
            entries.push(CommitEntry {
                hash: hash.to_string(),
                message: message.to_string(),
            });
        }
    }
    Ok(entries)
}

/// PR info from GitHub CLI.
#[derive(Clone, serde::Serialize)]
pub struct PrInfo {
    pub number: u32,
    pub title: String,
    pub state: String,
    pub url: String,
}

/// `gh` exits 1 with these when the answer is "no PR" rather than a failure.
const NO_PR_ANSWERS: [&str; 3] = [
    "no pull requests found",
    "no git remotes found",
    "none of the git remotes configured for this repository point to a known GitHub host",
];

/// Check if a PR exists for a branch via `gh pr view`.
pub fn pr_status(gh: &GhBin, cwd: &Path, branch: &str) -> Result<Option<PrInfo>> {
    // The causes go into the message: callers flatten the error with `to_string()`.
    let output = gh
        .run(
            &["pr", "view", branch, "--json", "number,title,state,url"],
            cwd,
        )
        .map_err(|e| anyhow::anyhow!("gh pr view failed to run: {e}"))?;

    if output.timed_out {
        anyhow::bail!("gh pr view timed out");
    }
    if !output.success {
        if NO_PR_ANSWERS.iter().any(|a| output.stderr.contains(a)) {
            return Ok(None);
        }
        anyhow::bail!("gh pr view failed: {}", output.stderr.trim());
    }

    let val: serde_json::Value = serde_json::from_str(&output.stdout)
        .map_err(|e| anyhow::anyhow!("gh pr view returned an unreadable answer: {e}"))?;

    let number = val.get("number").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
    if number == 0 {
        anyhow::bail!("gh pr view returned no pull request number");
    }
    let title = val
        .get("title")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let state = val
        .get("state")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let url = val
        .get("url")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();

    Ok(Some(PrInfo {
        number,
        title,
        state,
        url,
    }))
}

/// Create a PR via `gh pr create`.
pub fn create_pr(
    gh: &GhBin,
    cwd: &Path,
    branch: &str,
    base: &str,
    title: &str,
    body: &str,
) -> Result<PrInfo> {
    let output = gh
        .run(
            &[
                "pr", "create", "--head", branch, "--base", base, "--title", title, "--body", body,
            ],
            cwd,
        )
        .context("failed to execute gh pr create")?;

    if !output.success {
        anyhow::bail!("gh pr create failed: {}", output.stderr);
    }

    let url = output
        .stdout
        .lines()
        .rev()
        .find(|l| l.starts_with("https://"))
        .unwrap_or("")
        .trim()
        .to_string();

    let number: Option<u32> = url.rsplit('/').next().and_then(|n| n.parse().ok());

    // The PR exists by now, so a failed read must not report the creation as failed.
    // `gh pr view` reads a branch named `123` as PR 123, hence the number check.
    if let Ok(Some(info)) = pr_status(gh, cwd, branch)
        && number.is_none_or(|n| n == info.number)
    {
        return Ok(info);
    }

    Ok(PrInfo {
        number: number.unwrap_or(0),
        title: title.to_string(),
        state: "OPEN".into(),
        url,
    })
}

/// Push the current branch to `origin` with upstream tracking.
/// Returns `true` if new commits were pushed, `false` if already up-to-date.
pub fn push(cwd: &Path, branch: &str) -> Result<bool> {
    let output = git()
        .args(["push", "-u", "origin", branch])
        .current_dir(cwd)
        .output()
        .context("failed to execute git push")?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        anyhow::bail!("git push failed: {stderr}");
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    let up_to_date = stderr.contains("Everything up-to-date");
    Ok(!up_to_date)
}

/// Commit shown in a PR preview.
#[derive(Clone, serde::Serialize)]
pub struct PrCommit {
    pub hash: String,
    pub subject: String,
}

/// Diffstat aggregate for a PR preview.
#[derive(Clone, serde::Serialize)]
pub struct PrDiffstat {
    pub added: u32,
    pub removed: u32,
    pub files: u32,
}

/// Data needed to prefill the Ship/PR preview dialog.
#[derive(Clone, serde::Serialize)]
pub struct PrPreviewData {
    pub base: String,
    pub commits: Vec<PrCommit>,
    pub diffstat: PrDiffstat,
    pub template: Option<String>,
    pub staged_count: u32,
    pub has_staged_diffstat: bool,
}

/// Build preview data for a PR: commits in `base..head`, diffstat, optional template.
pub fn pr_preview_data(cwd: &Path, base: &str, head: &str) -> Result<PrPreviewData> {
    let range = format!("{base}..{head}");

    let log_out = git()
        .args(["log", &range, "--format=%h%x00%s"])
        .current_dir(cwd)
        .output()
        .context("failed to execute git log for pr preview")?;
    if !log_out.status.success() {
        let stderr = String::from_utf8_lossy(&log_out.stderr);
        anyhow::bail!("git log {range} failed: {stderr}");
    }

    let log_stdout = String::from_utf8_lossy(&log_out.stdout);
    let mut seen_subjects: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut commits: Vec<PrCommit> = Vec::new();
    for line in log_stdout.lines() {
        let mut parts = line.splitn(2, '\0');
        let Some(hash) = parts.next() else { continue };
        let Some(subject) = parts.next() else {
            continue;
        };
        if !seen_subjects.insert(subject.to_string()) {
            continue;
        }
        commits.push(PrCommit {
            hash: hash.to_string(),
            subject: subject.to_string(),
        });
    }

    let diff_out = git()
        .args(["diff", "--shortstat", &range])
        .current_dir(cwd)
        .output()
        .context("failed to execute git diff --shortstat for pr preview")?;
    let diff_stdout = String::from_utf8_lossy(&diff_out.stdout);

    let mut added = 0u32;
    let mut removed = 0u32;
    let mut files = 0u32;
    for part in diff_stdout.split(',') {
        let part = part.trim();
        let parsed: Option<u32> = part.split_whitespace().next().and_then(|s| s.parse().ok());
        if let Some(n) = parsed {
            if part.contains("insertion") {
                added = n;
            } else if part.contains("deletion") {
                removed = n;
            } else if part.contains("file") {
                files = n;
            }
        }
    }

    let template_path = cwd.join(".nergal").join("pr-template.md");
    let template = std::fs::read_to_string(&template_path).ok();

    let staged = staged_files(cwd).unwrap_or_default();
    let staged_count = staged.len() as u32;
    let mut has_staged_diffstat = false;
    if staged_count > 0 {
        let staged_diff = git()
            .args(["diff", "--cached", "--shortstat"])
            .current_dir(cwd)
            .output();
        if let Ok(out) = staged_diff {
            has_staged_diffstat = !String::from_utf8_lossy(&out.stdout).trim().is_empty();
        }
    }

    Ok(PrPreviewData {
        base: base.to_string(),
        commits,
        diffstat: PrDiffstat {
            added,
            removed,
            files,
        },
        template,
        staged_count,
        has_staged_diffstat,
    })
}

/// CI checks aggregate from `gh pr checks`.
#[derive(Clone, serde::Serialize)]
pub struct PrChecks {
    pub pr_number: u32,
    pub passing: u32,
    pub failing: u32,
    pub pending: u32,
    pub total: u32,
}

/// Query CI checks for a PR via `gh pr checks <n> --json state,bucket`.
pub fn pr_checks(gh: &GhBin, cwd: &Path, pr_number: u32) -> Result<PrChecks> {
    let pr_arg = pr_number.to_string();
    let output = gh
        .run(&["pr", "checks", &pr_arg, "--json", "state,bucket"], cwd)
        .map_err(|e| anyhow::anyhow!("gh pr checks failed to run: {e}"))?;
    if output.timed_out {
        anyhow::bail!("gh pr checks timed out");
    }

    // gh exits non-zero when a check fails or is pending; the JSON on stdout is still valid.
    let rows: Vec<serde_json::Value> = match serde_json::from_str(&output.stdout) {
        Ok(rows) => rows,
        Err(_) if output.stderr.contains("no checks reported on the") => Vec::new(),
        Err(e) if output.stderr.trim().is_empty() => {
            anyhow::bail!("gh pr checks returned an unreadable answer: {e}")
        }
        Err(_) => anyhow::bail!("gh pr checks failed: {}", output.stderr.trim()),
    };

    let mut passing = 0u32;
    let mut failing = 0u32;
    let mut pending = 0u32;
    for row in &rows {
        match row.get("bucket").and_then(|v| v.as_str()) {
            Some("pass" | "skipping") => passing += 1,
            Some("fail" | "cancel") => failing += 1,
            _ => pending += 1,
        }
    }

    Ok(PrChecks {
        pr_number,
        passing,
        failing,
        pending,
        total: rows.len() as u32,
    })
}

/// Whether `gh` is installed and authenticated.
pub fn gh_available(gh: &GhBin) -> bool {
    gh_available_bounded(gh).unwrap_or(false)
}

/// Like [`gh_available`], but a probe cut by the read deadline is an error, not "unavailable".
pub fn gh_available_bounded(gh: &GhBin) -> Result<bool> {
    let Ok(output) = gh.run(&["auth", "status"], Path::new(".")) else {
        return Ok(false);
    };
    if output.timed_out {
        anyhow::bail!("gh auth status timed out");
    }
    Ok(output.success)
}

/// Pull `target` branch into the current worktree via `git merge --no-ff --no-commit`,
/// leaving conflict markers on disk so the conflict tab can surface them.
/// Returns the list of conflicted files.
pub fn pull_target_into_worktree(cwd: &Path, target: &str) -> Result<Vec<String>> {
    let output = git()
        .args(["merge", "--no-ff", "--no-commit", target])
        .current_dir(cwd)
        .output()
        .context("failed to execute git merge")?;
    // Merge with conflicts exits non-zero but leaves markers; that's what we want.
    let _ = output;
    conflicted_files(cwd)
}

/// Finish a pending merge by committing staged resolutions.
pub fn complete_pending_merge(cwd: &Path) -> Result<String> {
    let output = git()
        .args(["commit", "--no-edit"])
        .current_dir(cwd)
        .output()
        .context("failed to execute git commit --no-edit")?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        anyhow::bail!("git commit --no-edit failed: {stderr}");
    }
    let rev = git()
        .args(["rev-parse", "--short", "HEAD"])
        .current_dir(cwd)
        .output()
        .context("failed to get merge commit hash")?;
    Ok(String::from_utf8_lossy(&rev.stdout).trim().to_string())
}

/// Whether the working tree is in the middle of a merge (MERGE_HEAD exists).
pub fn has_pending_merge(cwd: &Path) -> bool {
    let output = git()
        .args(["rev-parse", "--verify", "--quiet", "MERGE_HEAD"])
        .current_dir(cwd)
        .output();
    matches!(output, Ok(o) if o.status.success())
}

/// List files with merge conflicts.
pub fn conflicted_files(cwd: &Path) -> Result<Vec<String>> {
    let output = git()
        .args(["status", "--porcelain"])
        .current_dir(cwd)
        .output()
        .context("failed to execute git status for conflicts")?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        anyhow::bail!("git status failed: {stderr}");
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut files = Vec::new();
    for line in stdout.lines() {
        if line.len() < 4 {
            continue;
        }
        let xy = &line[..2];
        let rel_path = &line[3..];
        let is_conflict = matches!(xy, "UU" | "AA" | "DD" | "AU" | "UA" | "UD" | "DU");
        if is_conflict {
            files.push(rel_path.to_string());
        }
    }
    Ok(files)
}

/// Ours/theirs/merged content for a conflicted file.
#[derive(Clone, serde::Serialize)]
pub struct ConflictVersions {
    pub ours: String,
    pub theirs: String,
    pub merged: String,
}

fn git_show_stage(cwd: &Path, stage: u8, path: &str) -> String {
    let spec = format!(":{stage}:{path}");
    let output = git().args(["show", &spec]).current_dir(cwd).output();
    match output {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).into_owned(),
        _ => String::new(),
    }
}

/// Read ours/theirs/merged versions of a conflicted file.
///
/// `path` is caller-supplied (via `get_file_conflict_versions`), so it is
/// vetted through `fs_guard::resolve_within_base` before touching the
/// filesystem or `git show`. The repo-relative path handed to `git show` is
/// re-derived from the vetted, canonical path rather than trusting the raw
/// input — `git show` takes a ref-relative path, not an absolute one.
pub fn file_conflict_versions(cwd: &Path, path: &str) -> Result<ConflictVersions> {
    let merged_path =
        crate::fs_guard::resolve_within_base(cwd, path).map_err(|e| anyhow::anyhow!("{e}"))?;
    let canonical_cwd = dunce::canonicalize(cwd).context("failed to resolve session directory")?;
    let repo_rel_path = merged_path
        .strip_prefix(&canonical_cwd)
        .map_err(|_| anyhow::anyhow!("path escapes the session directory"))?
        .to_string_lossy()
        .into_owned();

    let ours = git_show_stage(cwd, 2, &repo_rel_path);
    let theirs = git_show_stage(cwd, 3, &repo_rel_path);
    let merged = std::fs::read_to_string(&merged_path).unwrap_or_default();
    Ok(ConflictVersions {
        ours,
        theirs,
        merged,
    })
}

/// Stage of the Ship pipeline, reported via progress callbacks.
#[derive(Clone, Copy, Debug)]
pub enum ShipStage {
    Commit,
    Push,
    Pr,
}

impl ShipStage {
    pub fn as_str(&self) -> &'static str {
        match self {
            ShipStage::Commit => "commit",
            ShipStage::Push => "push",
            ShipStage::Pr => "pr",
        }
    }
}

/// Result of a successful Ship pipeline.
#[derive(Clone, serde::Serialize)]
pub struct ShipResult {
    pub commit_hash: Option<String>,
    pub pr_info: PrInfo,
}

/// Enable auto-merge on an existing PR via `gh pr merge --auto --squash`.
pub fn enable_pr_auto_merge(gh: &GhBin, cwd: &Path, pr_number: u32) -> Result<()> {
    enable_pr_auto_merge_at(gh, cwd, pr_number, None)
}

/// `match_head` makes GitHub refuse the merge when the PR head moved since it was reviewed.
pub fn enable_pr_auto_merge_at(
    gh: &GhBin,
    cwd: &Path,
    pr_number: u32,
    match_head: Option<&str>,
) -> Result<()> {
    let pr_arg = pr_number.to_string();
    let mut args = vec!["pr", "merge", pr_arg.as_str(), "--auto", "--squash"];
    if let Some(oid) = match_head {
        args.extend(["--match-head-commit", oid]);
    }
    let output = gh
        .run(&args, cwd)
        .context("failed to execute gh pr merge --auto")?;
    if !output.success {
        anyhow::bail!("gh pr merge --auto failed: {}", output.stderr);
    }
    Ok(())
}

/// Compose commit (optional) + push + create PR. Invokes `on_stage` callback
/// with `(ShipStage, Ok)` as each stage completes so the caller can emit events.
#[allow(clippy::too_many_arguments)] // GhBin joined an already-wide public signature the tests call.
pub fn ship<F: Fn(ShipStage, bool)>(
    gh: &GhBin,
    cwd: &Path,
    branch: &str,
    base: &str,
    commit_message: Option<&str>,
    pr_title: &str,
    pr_body: &str,
    on_stage: F,
) -> Result<ShipResult> {
    let commit_hash = if let Some(message) = commit_message.filter(|m| !m.trim().is_empty()) {
        let staged = staged_files(cwd).unwrap_or_default();
        if staged.is_empty() {
            None
        } else {
            match commit(cwd, message) {
                Ok(h) => {
                    on_stage(ShipStage::Commit, true);
                    Some(h)
                }
                Err(e) => {
                    on_stage(ShipStage::Commit, false);
                    return Err(e);
                }
            }
        }
    } else {
        None
    };

    match push(cwd, branch) {
        Ok(_) => on_stage(ShipStage::Push, true),
        Err(e) => {
            on_stage(ShipStage::Push, false);
            return Err(e);
        }
    }

    let pr_info = match create_pr(gh, cwd, branch, base, pr_title, pr_body) {
        Ok(p) => {
            on_stage(ShipStage::Pr, true);
            p
        }
        Err(e) => {
            on_stage(ShipStage::Pr, false);
            return Err(e);
        }
    };

    Ok(ShipResult {
        commit_hash,
        pr_info,
    })
}

/// List all worktree paths for a git repository.
///
/// Parses the porcelain output of `git worktree list --porcelain`.
#[allow(dead_code)]
pub fn list_worktrees(repo_path: &Path) -> Result<Vec<String>> {
    let output = git()
        .args(["worktree", "list", "--porcelain"])
        .current_dir(repo_path)
        .output()
        .context("failed to execute git worktree list")?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        anyhow::bail!("git worktree list failed: {stderr}");
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut paths = Vec::new();

    for line in stdout.lines() {
        let Some(path) = line.strip_prefix("worktree ") else {
            continue;
        };
        paths.push(path.to_string());
    }

    Ok(paths)
}

/// A single entry in the stash stack.
#[derive(Clone, serde::Serialize)]
pub struct StashEntry {
    pub index: u32,
    pub message: String,
    pub branch: String,
    pub age: String,
}

/// Parse a single line of `git stash list --format='%gd%x09%cr%x09%gs'`.
///
/// Returns `None` for malformed lines. The `%gs` (subject) field has two
/// canonical shapes:
/// - `WIP on <branch>: <short-hash> <commit-subject>` — automatic stash
///   created without `-m`. We surface the commit subject as the message and
///   the branch as the captured branch.
/// - `On <branch>: <user-message>` — user-supplied message via `git stash
///   push -m <msg>`. The user-message is the visible part.
fn parse_stash_line(line: &str) -> Option<StashEntry> {
    let parts: Vec<&str> = line.splitn(3, '\t').collect();
    let [stash_ref, age, subject] = parts.as_slice() else {
        return None;
    };

    let inner = stash_ref.strip_prefix("stash@{")?.strip_suffix('}')?;
    let index: u32 = inner.parse().ok()?;

    let (branch, message) = if let Some(rest) = subject.strip_prefix("WIP on ") {
        let (b, m) = rest.split_once(": ")?;
        (b.to_string(), m.to_string())
    } else if let Some(rest) = subject.strip_prefix("On ") {
        let (b, m) = rest.split_once(": ")?;
        (b.to_string(), m.to_string())
    } else {
        ("".to_string(), subject.to_string())
    };

    Some(StashEntry {
        index,
        message,
        branch,
        age: age.to_string(),
    })
}

/// List all stashes on the stack.
pub fn stash_list(cwd: &Path) -> Result<Vec<StashEntry>> {
    let output = git()
        .args(["stash", "list", "--format=%gd%x09%cr%x09%gs"])
        .current_dir(cwd)
        .output()
        .context("failed to execute git stash list")?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        anyhow::bail!("git stash list failed: {stderr}");
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut entries = Vec::new();
    for line in stdout.lines() {
        if let Some(entry) = parse_stash_line(line) {
            entries.push(entry);
        }
    }
    Ok(entries)
}

/// Create a new stash from the current working tree (including untracked
/// files via `-u`). When `message` is empty, git falls back to the auto
/// "WIP on …" subject.
pub fn stash_create(cwd: &Path, message: &str) -> Result<()> {
    let mut args: Vec<&str> = vec!["stash", "push", "-u"];
    if !message.is_empty() {
        args.push("-m");
        args.push(message);
    }
    let output = git()
        .args(&args)
        .current_dir(cwd)
        .output()
        .context("failed to execute git stash push")?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        anyhow::bail!("git stash push failed: {stderr}");
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    // Git prints "No local changes to save" on stdout with success status when
    // there's nothing to stash. Surface that as an error so the UI can react.
    if stdout.contains("No local changes to save") {
        anyhow::bail!("No local changes to save");
    }
    Ok(())
}

fn stash_ref(index: u32) -> String {
    format!("stash@{{{index}}}")
}

/// Outcome of a `git stash apply`/`git stash pop`. Conflicts are reported as
/// data instead of as an error so the UI can route the user to the Conflicts
/// chip rather than surfacing a generic failure toast. `stash_kept` matches
/// git's own behavior: apply never drops the stash; pop drops it on a clean
/// merge but keeps it when conflicts force git to abort the drop step.
#[derive(Clone, serde::Serialize)]
pub struct StashApplyOutcome {
    pub conflicted_files: Vec<String>,
    pub stash_kept: bool,
}

/// Apply a stash without removing it from the stack. Conflicts produced by
/// the apply are returned as data — git exits non-zero when conflicts arise
/// but the apply itself succeeded with markers in the working tree.
pub fn stash_apply(cwd: &Path, index: u32) -> Result<StashApplyOutcome> {
    let output = git()
        .args(["stash", "apply", &stash_ref(index)])
        .current_dir(cwd)
        .output()
        .context("failed to execute git stash apply")?;
    if output.status.success() {
        return Ok(StashApplyOutcome {
            conflicted_files: Vec::new(),
            stash_kept: true,
        });
    }
    let conflicts = conflicted_files(cwd).unwrap_or_default();
    if !conflicts.is_empty() {
        return Ok(StashApplyOutcome {
            conflicted_files: conflicts,
            stash_kept: true,
        });
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    anyhow::bail!("git stash apply failed: {stderr}");
}

/// Apply a stash and drop it from the stack on success. On conflicts git
/// keeps the stash (so the user can retry), and we surface that via
/// `stash_kept = true`.
pub fn stash_pop(cwd: &Path, index: u32) -> Result<StashApplyOutcome> {
    let output = git()
        .args(["stash", "pop", &stash_ref(index)])
        .current_dir(cwd)
        .output()
        .context("failed to execute git stash pop")?;
    if output.status.success() {
        return Ok(StashApplyOutcome {
            conflicted_files: Vec::new(),
            stash_kept: false,
        });
    }
    let conflicts = conflicted_files(cwd).unwrap_or_default();
    if !conflicts.is_empty() {
        return Ok(StashApplyOutcome {
            conflicted_files: conflicts,
            stash_kept: true,
        });
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    anyhow::bail!("git stash pop failed: {stderr}");
}

/// Drop a stash without applying.
pub fn stash_drop(cwd: &Path, index: u32) -> Result<()> {
    let output = git()
        .args(["stash", "drop", &stash_ref(index)])
        .current_dir(cwd)
        .output()
        .context("failed to execute git stash drop")?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        anyhow::bail!("git stash drop failed: {stderr}");
    }
    Ok(())
}

/// Show the file list of a stash via `git stash show --name-only`.
pub fn stash_show(cwd: &Path, index: u32) -> Result<Vec<String>> {
    let output = git()
        .args(["stash", "show", "--name-only", &stash_ref(index)])
        .current_dir(cwd)
        .output()
        .context("failed to execute git stash show")?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        anyhow::bail!("git stash show failed: {stderr}");
    }
    Ok(String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter(|l| !l.is_empty())
        .map(String::from)
        .collect())
}

/// Create a new branch from a stash via `git stash branch <name> <ref>`.
/// The stash is dropped on success per git's default behavior.
pub fn stash_branch(cwd: &Path, index: u32, branch_name: &str) -> Result<()> {
    let output = git()
        .args(["stash", "branch", branch_name, &stash_ref(index)])
        .current_dir(cwd)
        .output()
        .context("failed to execute git stash branch")?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        anyhow::bail!("git stash branch failed: {stderr}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_stash_line_wip_form() {
        let line = "stash@{0}\t2 hours ago\tWIP on main: a1b2c3d fix login";
        let entry = parse_stash_line(line).expect("should parse");
        assert_eq!(entry.index, 0);
        assert_eq!(entry.branch, "main");
        assert_eq!(entry.message, "a1b2c3d fix login");
        assert_eq!(entry.age, "2 hours ago");
    }

    #[test]
    fn parse_stash_line_user_message_form() {
        let line = "stash@{3}\t5 minutes ago\tOn feature/x: rebase wip";
        let entry = parse_stash_line(line).expect("should parse");
        assert_eq!(entry.index, 3);
        assert_eq!(entry.branch, "feature/x");
        assert_eq!(entry.message, "rebase wip");
        assert_eq!(entry.age, "5 minutes ago");
    }

    #[test]
    fn parse_stash_line_malformed_returns_none() {
        assert!(parse_stash_line("not a stash line").is_none());
        assert!(parse_stash_line("stash@{abc}\t1m\tWIP on x: y").is_none());
        assert!(parse_stash_line("stash@{0}\tonly one tab").is_none());
    }

    #[test]
    fn parse_stash_line_message_with_colon() {
        // Colons inside the user message must not be split — only the first
        // ": " separator after the branch name counts.
        let line = "stash@{1}\t3 days ago\tOn main: feat: add new api endpoint";
        let entry = parse_stash_line(line).expect("should parse");
        assert_eq!(entry.branch, "main");
        assert_eq!(entry.message, "feat: add new api endpoint");
    }

    #[test]
    fn derive_merge_tmp_dir_is_unique_per_call() {
        let repo = Path::new("/tmp/fake-repo-for-derivation-test");
        let a = derive_merge_tmp_dir(repo);
        let b = derive_merge_tmp_dir(repo);
        assert_ne!(a, b, "two calls must never collide on the same tmp path");
        assert!(a.starts_with(repo.join(".worktrees").join("nergal")));
    }

    #[test]
    fn pid_is_alive_distinguishes_live_and_dead() {
        assert!(
            pid_is_alive(std::process::id()),
            "the test process itself must read as alive"
        );
        assert!(
            !pid_is_alive(u32::MAX),
            "a pid that cannot exist must read as dead"
        );
    }

    #[cfg(unix)]
    #[test]
    fn remove_worktree_permission_error_names_path_and_remedy() {
        use std::os::unix::fs::PermissionsExt;
        let tmp = tempfile::tempdir().unwrap();
        let repo = tmp.path().join("repo");
        std::fs::create_dir(&repo).unwrap();
        let run = |args: &[&str], cwd: &Path| {
            let out = git().args(args).current_dir(cwd).output().unwrap();
            assert!(
                out.status.success(),
                "git {args:?}: {}",
                String::from_utf8_lossy(&out.stderr)
            );
        };
        run(&["init", "-q", "-b", "main"], &repo);
        run(
            &[
                "-c",
                "user.email=t@t",
                "-c",
                "user.name=t",
                "commit",
                "-q",
                "--allow-empty",
                "-m",
                "init",
            ],
            &repo,
        );
        let wt = repo.join(".worktrees").join("nergal").join("locked");
        run(
            &[
                "worktree",
                "add",
                "-q",
                "-b",
                "nergal/locked",
                wt.to_str().unwrap(),
            ],
            &repo,
        );
        let sealed = wt.join("cache");
        std::fs::create_dir(&sealed).unwrap();
        std::fs::write(sealed.join("artifact"), "x").unwrap();
        std::fs::set_permissions(&sealed, std::fs::Permissions::from_mode(0o555)).unwrap();

        let err = remove_worktree(&repo, &wt).unwrap_err().to_string();

        std::fs::set_permissions(&sealed, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert!(err.contains(&wt.display().to_string()), "{err}");
        assert!(err.contains("sudo rm -rf"), "{err}");
    }

    /// Full git plumbing for the concurrency test below.
    fn init_repo_with_two_branch_pairs(repo: &Path) {
        assert!(
            git()
                .args(["init", "-q", "-b", "main"])
                .current_dir(repo)
                .status()
                .unwrap()
                .success()
        );
        assert!(
            git()
                .args(["config", "user.email", "test@nergal.dev"])
                .current_dir(repo)
                .status()
                .unwrap()
                .success()
        );
        assert!(
            git()
                .args(["config", "user.name", "Nergal Test"])
                .current_dir(repo)
                .status()
                .unwrap()
                .success()
        );
        std::fs::write(repo.join("README.md"), "init").unwrap();
        assert!(
            git()
                .args(["add", "-A"])
                .current_dir(repo)
                .status()
                .unwrap()
                .success()
        );
        assert!(
            git()
                .args(["commit", "-q", "-m", "init"])
                .current_dir(repo)
                .status()
                .unwrap()
                .success()
        );

        // Two independent target branches off the same initial commit, so the
        // two concurrent merges below never race on the same ref update.
        for target in ["target1", "target2"] {
            assert!(
                git()
                    .args(["branch", target, "main"])
                    .current_dir(repo)
                    .status()
                    .unwrap()
                    .success()
            );
        }
        // Two source branches, each adding one distinct file.
        for (source, file) in [("source1", "a.txt"), ("source2", "b.txt")] {
            assert!(
                git()
                    .args(["checkout", "-q", "-b", source, "main"])
                    .current_dir(repo)
                    .status()
                    .unwrap()
                    .success()
            );
            std::fs::write(repo.join(file), "content").unwrap();
            assert!(
                git()
                    .args(["add", "-A"])
                    .current_dir(repo)
                    .status()
                    .unwrap()
                    .success()
            );
            let msg = format!("add {file}");
            assert!(
                git()
                    .args(["commit", "-q", "-m", &msg])
                    .current_dir(repo)
                    .status()
                    .unwrap()
                    .success()
            );
        }
        assert!(
            git()
                .args(["checkout", "-q", "main"])
                .current_dir(repo)
                .status()
                .unwrap()
                .success()
        );
    }

    /// Whether `path` exists in `target`'s tree, via `git cat-file -e`.
    fn tree_has_file(repo: &Path, target: &str, path: &str) -> bool {
        git()
            .args(["cat-file", "-e", &format!("{target}:{path}")])
            .current_dir(repo)
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }

    #[test]
    fn squash_merge_concurrent_calls_do_not_interfere() {
        // Regression test for the bug this change fixes: the old code used ONE
        // fixed `_merge_tmp` path for every call, so two concurrent merges —
        // even into different targets — would race on the same directory and
        // the second's cleanup could delete the first's in-progress worktree.
        // With per-call unique paths, both merges below run genuinely
        // concurrently (synchronized to start together via a barrier) and must
        // each land only their own branch's content.
        use std::sync::{Arc, Barrier};

        let dir = tempfile::tempdir().unwrap();
        let repo = dir.path();
        init_repo_with_two_branch_pairs(repo);

        let barrier = Arc::new(Barrier::new(2));
        let (repo1, repo2) = (repo.to_path_buf(), repo.to_path_buf());
        let (b1, b2) = (barrier.clone(), barrier.clone());

        let t1 = std::thread::spawn(move || {
            b1.wait();
            squash_merge(&repo1, "source1", "target1", "merge source1")
        });
        let t2 = std::thread::spawn(move || {
            b2.wait();
            squash_merge(&repo2, "source2", "target2", "merge source2")
        });

        t1.join()
            .unwrap()
            .expect("merge into target1 should succeed");
        t2.join()
            .unwrap()
            .expect("merge into target2 should succeed");

        // Each target must contain ONLY its own branch's file — proves no
        // cross-merge content leakage through a shared temp worktree.
        assert!(tree_has_file(repo, "target1", "a.txt"));
        assert!(!tree_has_file(repo, "target1", "b.txt"));
        assert!(tree_has_file(repo, "target2", "b.txt"));
        assert!(!tree_has_file(repo, "target2", "a.txt"));

        // No leftover temp worktree directories after both merges complete.
        let worktrees_dir = repo.join(".worktrees").join("nergal");
        if worktrees_dir.exists() {
            let leftover: Vec<_> = std::fs::read_dir(&worktrees_dir)
                .unwrap()
                .flatten()
                .filter(|e| e.file_name().to_string_lossy().starts_with("_merge_tmp"))
                .collect();
            assert!(leftover.is_empty(), "leftover merge tmp dirs: {leftover:?}");
        }
    }

    #[test]
    fn squash_merge_sequential_calls_leave_no_residue() {
        // Complements the concurrency test with the simpler sequential case:
        // two back-to-back merges into the same target must both land
        // correctly and never accumulate `_merge_tmp*` residue between calls.
        let dir = tempfile::tempdir().unwrap();
        let repo = dir.path();
        init_repo_with_two_branch_pairs(repo);

        squash_merge(repo, "source1", "target1", "merge source1").unwrap();
        squash_merge(repo, "source2", "target1", "merge source2").unwrap();

        assert!(tree_has_file(repo, "target1", "a.txt"));
        assert!(tree_has_file(repo, "target1", "b.txt"));

        let worktrees_dir = repo.join(".worktrees").join("nergal");
        if worktrees_dir.exists() {
            let leftover: Vec<_> = std::fs::read_dir(&worktrees_dir)
                .unwrap()
                .flatten()
                .filter(|e| e.file_name().to_string_lossy().starts_with("_merge_tmp"))
                .collect();
            assert!(leftover.is_empty(), "leftover merge tmp dirs: {leftover:?}");
        }
    }
}

#[cfg(test)]
#[path = "worktree_env_tests.rs"]
mod env_tests;

#[cfg(all(test, target_os = "linux"))]
#[path = "worktree_reclaim_tests.rs"]
mod reclaim_tests;

#[cfg(test)]
#[path = "worktree_local_branches_tests.rs"]
mod local_branches_tests;

#[cfg(test)]
#[path = "worktree_local_branches_review_tests.rs"]
mod local_branches_review_tests;

#[cfg(all(test, unix))]
#[path = "worktree_branch_tests.rs"]
mod branch_tests;

#[cfg(all(test, unix))]
#[path = "worktree_review_tests.rs"]
mod review_tests;

#[cfg(all(test, unix))]
#[path = "worktree_include_tests.rs"]
mod include_tests;
