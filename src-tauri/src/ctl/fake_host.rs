use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use serde_json::{Value, json};
use tokio::sync::oneshot;

use super::CtlError;
use super::caller::ProcInfo;
use super::cancel::CancelToken;
use super::host::{ConfirmOutcome, ConfirmPrompt, CtlHost, DeferredActivation, RequestOutcome};
use super::spawn_guard::SpawnTicket;
use crate::agents::state::AgentRuntimeState;
use crate::config::{AgentControlConfig, Config, ConfigHandle};
use crate::db::{ActivityEntry, Database};
use crate::mcp::DaemonContext;
use crate::mcp::worktree_sessions::{PendingWorktreeRequest, WorktreeGateState};
use crate::models::{Session, SessionStatus};

pub(crate) enum ConfirmStep {
    Outcome(ConfirmOutcome),
    Block,
    Do(Box<dyn FnOnce() + Send>, ConfirmOutcome),
}

#[derive(Debug, Clone)]
pub(crate) struct FrontendCall {
    pub command: String,
    pub args: Value,
    pub replay: bool,
}

type BuildFn = Arc<dyn Fn(&PendingWorktreeRequest) -> Result<Session, String> + Send + Sync>;
type FrontendHook = Arc<dyn Fn(&str) + Send + Sync>;
type ApproveFn = Arc<dyn Fn(&str) -> Result<Session, String> + Send + Sync>;
type OpenBranchFn = Arc<dyn Fn(&str, &str) -> Result<Session, String> + Send + Sync>;
type CleanupFn = Arc<dyn Fn(&str) -> Result<crate::commands::CleanupResult, String> + Send + Sync>;

/// Scripted stand-in for the app host. `confirm` mirrors `AppCtlHost`: a timed-out or
/// cancelled dialog emits `ctl:confirm-cancel` before it returns.
pub(crate) struct FakeHost {
    ready: AtomicBool,
    emits: Mutex<Vec<(String, Value)>>,
    frontend_calls: Mutex<Vec<FrontendCall>>,
    frontend_script: Mutex<HashMap<String, VecDeque<Result<Value, CtlError>>>>,
    confirm_script: Mutex<VecDeque<ConfirmStep>>,
    confirm_prompts: Mutex<Vec<ConfirmPrompt>>,
    confirm_release: Mutex<Option<oneshot::Sender<ConfirmOutcome>>>,
    confirm_cancel_seen: AtomicUsize,
    build_fn: Mutex<Option<BuildFn>>,
    build_calls: Mutex<Vec<PendingWorktreeRequest>>,
    build_counter: AtomicUsize,
    worktree_count: Mutex<Option<usize>>,
    approve_fn: Mutex<Option<ApproveFn>>,
    approve_calls: Mutex<Vec<String>>,
    gate: Mutex<Option<WorktreeGateState>>,
    resolved: Mutex<Vec<(String, RequestOutcome)>>,
    activities: Mutex<Vec<ActivityEntry>>,
    deferred: Mutex<Vec<DeferredActivation>>,
    spawned: Mutex<Vec<(String, Option<SpawnTicket>)>>,
    frontend_hook: Mutex<Option<FrontendHook>>,
    open_branch_fn: Mutex<Option<OpenBranchFn>>,
    open_branch_calls: Mutex<Vec<(String, String)>>,
    cleanup_fn: Mutex<Option<CleanupFn>>,
    cleanup_calls: Mutex<Vec<String>>,
}

impl FakeHost {
    pub(crate) fn new() -> Arc<Self> {
        Arc::new(Self {
            frontend_hook: Mutex::new(None),
            open_branch_fn: Mutex::new(None),
            open_branch_calls: Mutex::new(Vec::new()),
            cleanup_fn: Mutex::new(None),
            cleanup_calls: Mutex::new(Vec::new()),
            ready: AtomicBool::new(true),
            emits: Mutex::new(Vec::new()),
            frontend_calls: Mutex::new(Vec::new()),
            frontend_script: Mutex::new(HashMap::new()),
            confirm_script: Mutex::new(VecDeque::new()),
            confirm_prompts: Mutex::new(Vec::new()),
            confirm_release: Mutex::new(None),
            confirm_cancel_seen: AtomicUsize::new(0),
            build_fn: Mutex::new(None),
            build_calls: Mutex::new(Vec::new()),
            build_counter: AtomicUsize::new(0),
            worktree_count: Mutex::new(Some(1)),
            approve_fn: Mutex::new(None),
            approve_calls: Mutex::new(Vec::new()),
            gate: Mutex::new(None),
            resolved: Mutex::new(Vec::new()),
            activities: Mutex::new(Vec::new()),
            deferred: Mutex::new(Vec::new()),
            spawned: Mutex::new(Vec::new()),
        })
    }

    pub(crate) fn on_frontend_call(&self, hook: impl Fn(&str) + Send + Sync + 'static) {
        *self.frontend_hook.lock().unwrap() = Some(Arc::new(hook));
    }

    pub(crate) fn set_open_branch(
        &self,
        f: impl Fn(&str, &str) -> Result<Session, String> + Send + Sync + 'static,
    ) {
        *self.open_branch_fn.lock().unwrap() = Some(Arc::new(f));
    }

    pub(crate) fn set_cleanup(
        &self,
        f: impl Fn(&str) -> Result<crate::commands::CleanupResult, String> + Send + Sync + 'static,
    ) {
        *self.cleanup_fn.lock().unwrap() = Some(Arc::new(f));
    }

    pub(crate) fn open_branch_calls(&self) -> Vec<(String, String)> {
        self.open_branch_calls.lock().unwrap().clone()
    }

    pub(crate) fn cleanup_calls(&self) -> Vec<String> {
        self.cleanup_calls.lock().unwrap().clone()
    }

    pub(crate) fn set_ready(&self, ready: bool) {
        self.ready.store(ready, Ordering::SeqCst);
    }

    pub(crate) fn script_frontend(&self, command: &str, answers: Vec<Result<Value, CtlError>>) {
        self.frontend_script
            .lock()
            .unwrap()
            .insert(command.to_string(), answers.into());
    }

    pub(crate) fn script_confirm(&self, step: ConfirmStep) {
        self.confirm_script.lock().unwrap().push_back(step);
    }

    pub(crate) fn release_confirm(&self, outcome: ConfirmOutcome) {
        if let Some(tx) = self.confirm_release.lock().unwrap().take() {
            let _ = tx.send(outcome);
        }
    }

    pub(crate) fn set_build(
        &self,
        f: impl Fn(&PendingWorktreeRequest) -> Result<Session, String> + Send + Sync + 'static,
    ) {
        *self.build_fn.lock().unwrap() = Some(Arc::new(f));
    }

    pub(crate) fn set_approve(
        &self,
        f: impl Fn(&str) -> Result<Session, String> + Send + Sync + 'static,
    ) {
        *self.approve_fn.lock().unwrap() = Some(Arc::new(f));
    }

    pub(crate) fn set_worktree_count(&self, count: Option<usize>) {
        *self.worktree_count.lock().unwrap() = count;
    }

    pub(crate) fn set_gate(&self, gate: WorktreeGateState) {
        *self.gate.lock().unwrap() = Some(gate);
    }

    pub(crate) fn emits(&self) -> Vec<(String, Value)> {
        self.emits.lock().unwrap().clone()
    }

    pub(crate) fn emitted(&self, event: &str) -> Vec<Value> {
        self.emits()
            .into_iter()
            .filter(|(name, _)| name == event)
            .map(|(_, payload)| payload)
            .collect()
    }

    pub(crate) fn frontend_calls(&self) -> Vec<FrontendCall> {
        self.frontend_calls.lock().unwrap().clone()
    }

    pub(crate) fn calls_to(&self, command: &str) -> Vec<FrontendCall> {
        self.frontend_calls()
            .into_iter()
            .filter(|call| call.command == command)
            .collect()
    }

    pub(crate) fn confirm_prompts(&self) -> Vec<ConfirmPrompt> {
        self.confirm_prompts.lock().unwrap().clone()
    }

    pub(crate) fn confirm_cancels_seen(&self) -> usize {
        self.confirm_cancel_seen.load(Ordering::SeqCst)
    }

    pub(crate) fn build_calls(&self) -> Vec<PendingWorktreeRequest> {
        self.build_calls.lock().unwrap().clone()
    }

    pub(crate) fn approve_calls(&self) -> Vec<String> {
        self.approve_calls.lock().unwrap().clone()
    }

    pub(crate) fn activities(&self) -> Vec<ActivityEntry> {
        self.activities.lock().unwrap().clone()
    }

    pub(crate) fn deferred(&self) -> Vec<DeferredActivation> {
        self.deferred.lock().unwrap().clone()
    }

    pub(crate) fn spawned_ids(&self) -> Vec<String> {
        self.spawned
            .lock()
            .unwrap()
            .iter()
            .map(|(id, _)| id.clone())
            .collect()
    }

    pub(crate) fn spawned_ticket_count(&self) -> usize {
        self.spawned
            .lock()
            .unwrap()
            .iter()
            .filter(|(_, ticket)| ticket.is_some())
            .count()
    }

    pub(crate) fn drop_spawned_tickets(&self) {
        self.spawned.lock().unwrap().clear();
    }

    pub(crate) async fn wait_for_confirm(&self) {
        for _ in 0..400 {
            if !self.confirm_prompts().is_empty() {
                return;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    }

    fn answer(&self, command: &str, args: Value, replay: bool) -> Result<Value, CtlError> {
        self.frontend_calls.lock().unwrap().push(FrontendCall {
            command: command.to_string(),
            args,
            replay,
        });
        let hook = self.frontend_hook.lock().unwrap().clone();
        if let Some(hook) = hook {
            hook(command);
        }
        if !self.ready.load(Ordering::SeqCst) {
            return Err(CtlError::new("frontend_unavailable", "not ready"));
        }
        self.frontend_script
            .lock()
            .unwrap()
            .get_mut(command)
            .and_then(VecDeque::pop_front)
            .unwrap_or_else(|| Ok(json!({})))
    }
}

pub(crate) fn session_row(id: &str, workspace_id: &str, name: &str) -> Session {
    Session {
        id: id.to_string(),
        name: name.to_string(),
        workspace_id: workspace_id.to_string(),
        worktree_path: None,
        worktree_branch: None,
        merge_target: None,
        status: SessionStatus::Idle,
        created_at: 0,
        updated_at: 0,
        agent_id: "claude-code".to_string(),
        agent_internal_session_id: None,
        agent_capabilities: Vec::new(),
        worktree_pending_delete: false,
        pinned_note_paths: Vec::new(),
        launch_options: None,
        env_shells: Vec::new(),
        active_clickup_task_id: None,
        pinned_clickup_task_ids: Vec::new(),
        active_linear_issue_id: None,
        pinned_linear_issue_ids: Vec::new(),
    }
}

#[async_trait]
impl CtlHost for FakeHost {
    fn frontend_ready(&self) -> bool {
        self.ready.load(Ordering::SeqCst)
    }

    async fn frontend_call(
        &self,
        command: &str,
        args: Value,
        _timeout: Duration,
    ) -> Result<Value, CtlError> {
        self.answer(command, args, false)
    }

    async fn frontend_call_replay(
        &self,
        command: &str,
        args: Value,
        _timeout: Duration,
    ) -> Result<Value, CtlError> {
        self.answer(command, args, true)
    }

    async fn confirm(
        &self,
        prompt: ConfirmPrompt,
        _timeout: Duration,
        cancel: &mut CancelToken,
    ) -> ConfirmOutcome {
        self.confirm_prompts.lock().unwrap().push(prompt);
        if !self.ready.load(Ordering::SeqCst) {
            return ConfirmOutcome::Unavailable;
        }
        let step = self
            .confirm_script
            .lock()
            .unwrap()
            .pop_front()
            .unwrap_or(ConfirmStep::Outcome(ConfirmOutcome::Allow));
        let outcome = match step {
            ConfirmStep::Outcome(outcome) => outcome,
            ConfirmStep::Do(action, outcome) => {
                action();
                outcome
            }
            ConfirmStep::Block => {
                let (tx, rx) = oneshot::channel();
                *self.confirm_release.lock().unwrap() = Some(tx);
                tokio::select! {
                    reply = rx => reply.unwrap_or(ConfirmOutcome::Cancelled),
                    () = cancel.cancelled() => {
                        self.confirm_cancel_seen.fetch_add(1, Ordering::SeqCst);
                        ConfirmOutcome::Cancelled
                    }
                }
            }
        };
        if matches!(
            outcome,
            ConfirmOutcome::TimedOut | ConfirmOutcome::Cancelled
        ) {
            self.emit("ctl:confirm-cancel", json!({}));
        }
        outcome
    }

    fn emit(&self, event: &str, payload: Value) {
        self.emits
            .lock()
            .unwrap()
            .push((event.to_string(), payload));
    }

    fn spawn_auto_approve(&self, request_id: String, ticket: Option<SpawnTicket>) {
        self.spawned.lock().unwrap().push((request_id, ticket));
    }

    async fn build_worktree(&self, req: PendingWorktreeRequest) -> Result<Session, String> {
        self.build_calls.lock().unwrap().push(req.clone());
        let scripted = self.build_fn.lock().unwrap().clone();
        match scripted {
            Some(build) => build(&req),
            None => {
                let n = self.build_counter.fetch_add(1, Ordering::SeqCst);
                let name = req
                    .branch_name
                    .clone()
                    .unwrap_or_else(|| "agent worktree".into());
                let mut session = session_row(&format!("built-{n}"), &req.workspace_id, &name);
                session.worktree_path =
                    Some(req.repo_path.join(".worktrees").join(format!("built-{n}")));
                Ok(session)
            }
        }
    }

    async fn scratchpad_set_path(&self, path: String) -> Result<String, String> {
        Ok(path)
    }

    async fn worktree_count(&self, _repo: PathBuf) -> Option<usize> {
        *self.worktree_count.lock().unwrap()
    }

    async fn approve_request(&self, request_id: &str) -> Result<Session, String> {
        self.approve_calls
            .lock()
            .unwrap()
            .push(request_id.to_string());
        let scripted = self.approve_fn.lock().unwrap().clone();
        match scripted {
            Some(approve) => approve(request_id),
            None => Err("no scripted approval".into()),
        }
    }

    fn resolve_request(&self, request_id: &str, outcome: RequestOutcome) {
        if let Some(gate) = self.gate.lock().unwrap().as_ref() {
            gate.resolve(request_id, outcome.clone());
        }
        self.resolved
            .lock()
            .unwrap()
            .push((request_id.to_string(), outcome));
    }

    fn record_activity(&self, entry: ActivityEntry) {
        self.activities.lock().unwrap().push(entry);
    }

    fn defer_activation(&self, activation: DeferredActivation) {
        self.deferred.lock().unwrap().push(activation);
    }

    fn take_deferred(&self, session_id: &str) -> Option<DeferredActivation> {
        let mut queue = self.deferred.lock().unwrap();
        let at = queue.iter().position(|a| a.session.id == session_id)?;
        Some(queue.remove(at))
    }

    fn drain_deferred(&self) -> Vec<DeferredActivation> {
        std::mem::take(&mut *self.deferred.lock().unwrap())
    }

    async fn open_branch_session(
        &self,
        workspace_id: String,
        branch: String,
    ) -> Result<Session, String> {
        self.open_branch_calls
            .lock()
            .unwrap()
            .push((workspace_id.clone(), branch.clone()));
        let scripted = self.open_branch_fn.lock().unwrap().clone();
        match scripted {
            Some(open) => open(&workspace_id, &branch),
            None => Err("no scripted branch session".into()),
        }
    }

    async fn cleanup_merged_session(
        &self,
        session_id: String,
    ) -> Result<crate::commands::CleanupResult, String> {
        self.cleanup_calls.lock().unwrap().push(session_id.clone());
        let scripted = self.cleanup_fn.lock().unwrap().clone();
        match scripted {
            Some(cleanup) => cleanup(&session_id),
            None => Err("no scripted cleanup".into()),
        }
    }
}

#[derive(Default)]
pub(crate) struct FakeProc {
    pub chains: HashMap<u32, Vec<u32>>,
    pub exes: HashMap<u32, String>,
    pub starts: HashMap<u32, u64>,
}

impl ProcInfo for FakeProc {
    fn ancestors(&self, pid: u32, depth: usize) -> Vec<u32> {
        self.chains
            .get(&pid)
            .map(|chain| chain.iter().copied().take(depth).collect())
            .unwrap_or_default()
    }

    fn exe_name(&self, pid: u32) -> Option<String> {
        self.exes.get(&pid).cloned()
    }

    fn start_time(&self, pid: u32) -> Option<u64> {
        self.starts.get(&pid).copied()
    }
}

pub(crate) fn init_git_repo(path: &std::path::Path) {
    std::fs::create_dir_all(path).unwrap();
    let git = |args: &[&str]| {
        let status = std::process::Command::new("git")
            .args([
                "-c",
                "user.name=nergal-test",
                "-c",
                "user.email=test@example.invalid",
            ])
            .args(args)
            .current_dir(path)
            .output()
            .unwrap()
            .status;
        assert!(status.success(), "git {args:?} failed");
    };
    git(&["init", "-q"]);
    git(&["commit", "-q", "--allow-empty", "-m", "init"]);
}

pub(crate) fn write_config(path: &std::path::Path, cfg: &Config) {
    std::fs::write(path, serde_json::to_string(cfg).unwrap()).unwrap();
}

pub(crate) fn read_config(path: &std::path::Path) -> Config {
    Config::load_read_only_from(path)
}

pub(crate) struct TestEnv {
    pub dir: tempfile::TempDir,
    pub config_path: PathBuf,
    pub notified: Arc<Mutex<Vec<u64>>>,
    pub host: Arc<FakeHost>,
    pub ctx: DaemonContext,
}

impl TestEnv {
    pub(crate) fn new(control: AgentControlConfig) -> Self {
        Self::with_config(Config {
            agent_control: control,
            ..Config::default()
        })
    }

    pub(crate) fn with_config(cfg: Config) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let config_path = dir.path().join("config.json");
        write_config(&config_path, &cfg);
        let notified: Arc<Mutex<Vec<u64>>> = Arc::new(Mutex::new(Vec::new()));
        let seen = notified.clone();
        let handle = ConfigHandle::for_tests(
            config_path.clone(),
            Arc::new(move |_, rev| seen.lock().unwrap().push(rev)),
        );
        let host = FakeHost::new();
        let db = Arc::new(Mutex::new(Database::open_in_memory().unwrap()));
        let ctx = DaemonContext {
            db,
            agents: AgentRuntimeState::bootstrap().unwrap(),
            delivery: Arc::new(crate::mcp::delivery::NoopDelivery),
            worktree_gate: WorktreeGateState::default(),
            ctl: super::CtlRuntime::for_tests(host.clone(), handle, Arc::new(FakeProc::default())),
        };
        Self {
            dir,
            config_path,
            notified,
            host,
            ctx,
        }
    }

    pub(crate) fn control(&self) -> AgentControlConfig {
        read_config(&self.config_path).agent_control
    }

    pub(crate) fn set_control(&self, control: AgentControlConfig) {
        let mut cfg = read_config(&self.config_path);
        cfg.agent_control = control;
        write_config(&self.config_path, &cfg);
    }

    pub(crate) fn rows(&self) -> Vec<ActivityEntry> {
        self.ctx
            .with_db(|db| db.list_agent_activity(100, None))
            .unwrap_or_default()
    }

    pub(crate) fn seed_workspace(&self, id: &str) -> PathBuf {
        let repo = self.dir.path().join(format!("repo-{id}"));
        std::fs::create_dir_all(repo.join(".git")).unwrap();
        self.ctx
            .with_db(|db| db.create_workspace(id, id, &repo.to_string_lossy()))
            .unwrap();
        repo
    }

    pub(crate) fn seed_session(&self, id: &str, workspace_id: &str, name: &str) -> Session {
        let session = session_row(id, workspace_id, name);
        self.ctx.with_db(|db| db.create_session(&session)).unwrap();
        session
    }
}
