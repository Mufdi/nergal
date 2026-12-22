use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::{Value, json};

use crate::config::AgentControlConfig;
use crate::ctl::CtlRuntime;
use crate::ctl::cancel::CancelToken;
use crate::ctl::confine::ConfinementDirs;
use crate::ctl::fake_host::{ConfirmStep, FakeHost, TestEnv, session_row};
use crate::ctl::host::ConfirmOutcome;
use crate::mcp::CallerInfo;
use crate::models::Session;

pub(crate) const ON: AgentControlConfig = AgentControlConfig {
    enabled: true,
    free_mode: false,
};
pub(crate) const FREE: AgentControlConfig = AgentControlConfig {
    enabled: true,
    free_mode: true,
};

pub(crate) fn git(dir: &Path, args: &[&str]) -> String {
    let out = std::process::Command::new("git")
        .args([
            "-c",
            "user.name=nergal-test",
            "-c",
            "user.email=test@example.invalid",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

pub(crate) fn init_repo(path: &Path) {
    std::fs::create_dir_all(path).unwrap();
    git(path, &["init", "-q", "-b", "main"]);
    git(path, &["config", "user.name", "nergal-test"]);
    git(path, &["config", "user.email", "test@example.invalid"]);
    std::fs::write(path.join("README.md"), "base\n").unwrap();
    git(path, &["add", "README.md"]);
    git(path, &["commit", "-q", "-m", "init"]);
}

pub(crate) fn caller(session: &str) -> CallerInfo {
    CallerInfo {
        session: Some(session.into()),
        label: format!("agent {session}"),
        peer_pid: None,
    }
}

pub(crate) fn external_caller() -> CallerInfo {
    CallerInfo {
        session: None,
        label: "external: zsh (pid 4242)".into(),
        peer_pid: Some(4242),
    }
}

pub(crate) fn reason(envelope: &Value) -> &str {
    envelope["error"]["reason"].as_str().unwrap_or_default()
}

pub(crate) struct Gf {
    pub env: TestEnv,
    pub dirs: ConfinementDirs,
}

impl Gf {
    pub(crate) fn new(control: AgentControlConfig) -> Self {
        let mut env = TestEnv::new(control);
        let home = env.dir.path().join("home");
        let dirs = ConfinementDirs {
            config_dir: home.join(".config/nergal"),
            data_dir: home.join(".local/share/nergal"),
            ipc_dir: env.dir.path().join("ipc"),
            home,
        };
        for dir in [&dirs.config_dir, &dirs.data_dir, &dirs.ipc_dir] {
            std::fs::create_dir_all(dir).unwrap();
        }
        let ctl = env.ctx.ctl.clone().with_confinement(dirs.clone());
        env.ctx.ctl = ctl;
        Self { env, dirs }
    }

    pub(crate) fn host(&self) -> &Arc<FakeHost> {
        &self.env.host
    }

    pub(crate) fn runtime(&mut self, change: impl FnOnce(CtlRuntime) -> CtlRuntime) {
        let current = self.env.ctx.ctl.clone();
        self.env.ctx.ctl = change(current);
    }

    pub(crate) fn root(&self) -> &Path {
        self.env.dir.path()
    }

    pub(crate) fn workspace(&self, id: &str) -> PathBuf {
        let repo = self.root().join(format!("repo-{id}"));
        init_repo(&repo);
        self.env
            .ctx
            .with_db(|db| db.create_workspace(id, id, &repo.to_string_lossy()))
            .unwrap();
        repo
    }

    pub(crate) fn session(&self, id: &str, workspace_id: &str) -> Session {
        self.env.seed_session(id, workspace_id, id)
    }

    pub(crate) fn worktree_session(
        &self,
        id: &str,
        workspace_id: &str,
        repo: &Path,
        branch: &str,
    ) -> PathBuf {
        let worktree = self.root().join(format!("wt-{id}"));
        git(
            repo,
            &[
                "worktree",
                "add",
                "-q",
                "-b",
                branch,
                &worktree.to_string_lossy(),
            ],
        );
        let mut row = session_row(id, workspace_id, id);
        row.worktree_path = Some(worktree.clone());
        row.worktree_branch = Some(branch.to_string());
        self.env.ctx.with_db(|db| db.create_session(&row)).unwrap();
        worktree
    }

    pub(crate) async fn run(&self, who: &CallerInfo, command: &str, args: Value) -> Value {
        crate::ctl::execute(
            &self.env.ctx,
            who,
            &json!({"command": command, "args": args}),
            CancelToken::never(),
        )
        .await
    }

    pub(crate) fn script(&self, step: ConfirmStep) {
        self.host().script_confirm(step);
    }

    pub(crate) fn deny(&self) {
        self.script(ConfirmStep::Outcome(ConfirmOutcome::Deny));
    }

    pub(crate) fn allow(&self) {
        self.script(ConfirmStep::Outcome(ConfirmOutcome::Allow));
    }

    pub(crate) fn prompts(&self) -> usize {
        self.host().confirm_prompts().len()
    }

    pub(crate) fn details(&self, index: usize) -> Vec<(String, String)> {
        let prompt = serde_json::to_value(&self.host().confirm_prompts()[index]).unwrap();
        prompt["details"]
            .as_array()
            .map(|lines| {
                lines
                    .iter()
                    .map(|line| {
                        (
                            line["label"].as_str().unwrap_or_default().to_string(),
                            line["value"].as_str().unwrap_or_default().to_string(),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    pub(crate) fn domain_events(&self) -> Vec<Value> {
        self.host().emitted("ctl:domain-changed")
    }

    pub(crate) fn stub_gh(&self, body: &str) -> PathBuf {
        let bin = self.root().join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        let path = bin.join("gh");
        std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        path
    }

    pub(crate) fn short_read_limit(&mut self) {
        self.use_pools(8, 4);
    }

    pub(crate) fn use_pools(&mut self, local: usize, network: usize) {
        let pools = crate::ctl::commands::blocking::Pools::new(local, network)
            .with_read_limit(std::time::Duration::from_secs(1));
        self.runtime(|ctl| ctl.with_pools(pools));
    }

    pub(crate) fn use_gh(&mut self, program: PathBuf) {
        self.runtime(|ctl| ctl.with_gh(crate::worktree::GhBin::new(program)));
    }
}

pub(crate) fn make_fifo(path: &Path) {
    use std::os::unix::ffi::OsStrExt;
    let c = std::ffi::CString::new(path.as_os_str().as_bytes()).unwrap();
    let rc = unsafe { libc::mkfifo(c.as_ptr(), 0o600) };
    assert_eq!(rc, 0, "mkfifo failed: {}", std::io::Error::last_os_error());
}

pub(crate) fn fifo_reader(path: &Path) -> std::thread::JoinHandle<Vec<u8>> {
    use std::io::Read;
    use std::os::unix::fs::OpenOptionsExt;
    let mut file = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NONBLOCK)
        .open(path)
        .unwrap();
    std::thread::spawn(move || {
        let mut out = Vec::new();
        let mut buf = [0u8; 4096];
        let give_up = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while std::time::Instant::now() < give_up {
            match file.read(&mut buf) {
                Ok(0) if !out.is_empty() => break,
                Ok(0) => std::thread::sleep(std::time::Duration::from_millis(1)),
                Ok(n) => out.extend_from_slice(&buf[..n]),
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(std::time::Duration::from_millis(1))
                }
                Err(_) => break,
            }
        }
        out
    })
}

pub(crate) const GIT_FILES_NAMES: [&str; 74] = [
    "git.status",
    "git.info",
    "git.changed-files",
    "git.diff",
    "git.stage",
    "git.unstage",
    "git.commit",
    "git.rename-branch",
    "git.commits",
    "git.commit-files",
    "git.commit-diff",
    "git.branches",
    "git.pull-target",
    "git.push",
    "git.pending-merge",
    "git.complete-merge",
    "git.merge",
    "git.stash.list",
    "git.stash.create",
    "git.stash.apply",
    "git.stash.pop",
    "git.stash.drop",
    "git.stash.show",
    "git.stash.branch",
    "branch.list",
    "branch.commits",
    "branch.open-session",
    "branch.delete",
    "ship.run",
    "ship.preview",
    "pr.create",
    "pr.status",
    "pr.list",
    "pr.diff",
    "pr.checks",
    "pr.merge",
    "pr.auto-merge",
    "session.cleanup-merged",
    "conflict.list",
    "conflict.versions",
    "conflict.resolve",
    "conflict.prompt",
    "plan.get",
    "plan.list",
    "plan.load",
    "plan.save",
    "plan.diff",
    "plan.approve",
    "plan.reject",
    "annotation.list",
    "annotation.add",
    "annotation.delete",
    "annotation.clear",
    "spec-annotation.list",
    "spec-annotation.add",
    "spec-annotation.delete",
    "spec-annotation.clear",
    "spec-annotation.counts",
    "task.list",
    "task.clear-completed",
    "task.delete",
    "task.delete-all",
    "openspec.list",
    "openspec.read",
    "openspec.write",
    "openspec.dirs",
    "file.list",
    "file.search",
    "file.read",
    "file.write",
    "file.editors",
    "file.open-in-editor",
    "search.global",
    "session.transcript",
];
