use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::Result;
use async_trait::async_trait;
use serde_json::{Value, json};

use super::CtlError;
use super::cancel::{self, CancelToken};
use super::fake_host::{FakeHost, TestEnv, session_row};
use super::host::{
    ConfirmOutcome, ConfirmPrompt, CreateSessionRequest, CtlHost, DeferredActivation,
    RequestOutcome,
};
use super::spawn_guard::SpawnTicket;
use crate::agents::AgentId;
use crate::agents::state::OwnerKey;
use crate::config::{AgentControlConfig, Config};
use crate::db::ActivityEntry;
use crate::mcp::delivery::{EmitHandle, NotReady, SessionDelivery, SettleCallback};
use crate::mcp::worktree_sessions::{ApproveEdits, PendingWorktreeRequest, RequestKind};
use crate::mcp::{CallerInfo, DaemonContext};
use crate::models::{EnvShellDef, LaunchOptions, Session};
use crate::pty::{SearchError, SearchOutput};

pub(crate) const ON: AgentControlConfig = AgentControlConfig {
    enabled: true,
    free_mode: false,
};
pub(crate) const FREE: AgentControlConfig = AgentControlConfig {
    enabled: true,
    free_mode: true,
};
pub(crate) const OFF: AgentControlConfig = AgentControlConfig {
    enabled: false,
    free_mode: false,
};

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub(crate) struct CreatedCall {
    pub workspace_id: String,
    pub name: String,
    pub agent: String,
    pub launch_options: Option<LaunchOptions>,
    pub env_shells: Option<Vec<EnvShellDef>>,
    pub prompt: Option<String>,
}

#[derive(Debug, Clone)]
pub(crate) struct ResumeCall {
    pub session_id: String,
    pub requester: Option<String>,
    pub message: Option<String>,
}

#[derive(Debug, Clone)]
pub(crate) struct ApproveCall {
    pub request_id: String,
    pub edits: ApproveEdits,
    pub had_ticket: bool,
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub(crate) struct SearchCall {
    pub session_id: String,
    pub query: String,
    pub case_sensitive: bool,
    pub limit: usize,
}

type CreateFn = Box<dyn Fn(&CreatedCall) -> Result<Session, String> + Send + Sync>;

pub(crate) struct SlHost {
    pub inner: Arc<FakeHost>,
    pub confirm_timeouts: Mutex<Vec<Duration>>,
    pub created: Mutex<Vec<CreatedCall>>,
    pub resumed: Mutex<Vec<ResumeCall>>,
    pub approved: Mutex<Vec<ApproveCall>>,
    pub denied: Mutex<Vec<(String, String)>>,
    pub searched: Mutex<Vec<SearchCall>>,
    create_fn: Mutex<Option<CreateFn>>,
    approve_script: Mutex<VecDeque<Result<Session, String>>>,
    search_script: Mutex<VecDeque<Result<SearchOutput, SearchError>>>,
    resume_script: Mutex<VecDeque<Result<Session, String>>>,
    build_delay: Mutex<Option<Duration>>,
    pub finished_builds: Mutex<usize>,
}

impl SlHost {
    fn new(inner: Arc<FakeHost>) -> Arc<Self> {
        Arc::new(Self {
            inner,
            confirm_timeouts: Mutex::new(Vec::new()),
            created: Mutex::new(Vec::new()),
            resumed: Mutex::new(Vec::new()),
            approved: Mutex::new(Vec::new()),
            denied: Mutex::new(Vec::new()),
            searched: Mutex::new(Vec::new()),
            create_fn: Mutex::new(None),
            approve_script: Mutex::new(VecDeque::new()),
            search_script: Mutex::new(VecDeque::new()),
            resume_script: Mutex::new(VecDeque::new()),
            build_delay: Mutex::new(None),
            finished_builds: Mutex::new(0),
        })
    }

    pub(crate) fn script_create(
        &self,
        f: impl Fn(&CreatedCall) -> Result<Session, String> + Send + Sync + 'static,
    ) {
        *self.create_fn.lock().unwrap() = Some(Box::new(f));
    }

    pub(crate) fn script_approve(&self, answer: Result<Session, String>) {
        self.approve_script.lock().unwrap().push_back(answer);
    }

    pub(crate) fn script_resume(&self, answer: Result<Session, String>) {
        self.resume_script.lock().unwrap().push_back(answer);
    }

    pub(crate) fn script_search(&self, answer: Result<SearchOutput, SearchError>) {
        self.search_script.lock().unwrap().push_back(answer);
    }

    pub(crate) fn delay_builds(&self, delay: Duration) {
        *self.build_delay.lock().unwrap() = Some(delay);
    }

    pub(crate) fn created(&self) -> Vec<CreatedCall> {
        self.created.lock().unwrap().clone()
    }

    pub(crate) fn resumed(&self) -> Vec<ResumeCall> {
        self.resumed.lock().unwrap().clone()
    }

    pub(crate) fn approved(&self) -> Vec<ApproveCall> {
        self.approved.lock().unwrap().clone()
    }

    pub(crate) fn denied(&self) -> Vec<(String, String)> {
        self.denied.lock().unwrap().clone()
    }

    pub(crate) fn confirm_timeouts(&self) -> Vec<Duration> {
        self.confirm_timeouts.lock().unwrap().clone()
    }

    async fn simulate_build(&self) {
        let delay = *self.build_delay.lock().unwrap();
        if let Some(delay) = delay {
            tokio::time::sleep(delay).await;
        }
        *self.finished_builds.lock().unwrap() += 1;
    }
}

#[async_trait]
impl CtlHost for SlHost {
    fn frontend_ready(&self) -> bool {
        self.inner.frontend_ready()
    }

    async fn frontend_call(
        &self,
        command: &str,
        args: Value,
        timeout: Duration,
    ) -> Result<Value, CtlError> {
        self.inner.frontend_call(command, args, timeout).await
    }

    async fn frontend_call_replay(
        &self,
        command: &str,
        args: Value,
        timeout: Duration,
    ) -> Result<Value, CtlError> {
        self.inner
            .frontend_call_replay(command, args, timeout)
            .await
    }

    async fn confirm(
        &self,
        prompt: ConfirmPrompt,
        timeout: Duration,
        cancel: &mut CancelToken,
    ) -> ConfirmOutcome {
        self.confirm_timeouts.lock().unwrap().push(timeout);
        self.inner.confirm(prompt, timeout, cancel).await
    }

    fn emit(&self, event: &str, payload: Value) {
        self.inner.emit(event, payload);
    }

    fn spawn_auto_approve(&self, request_id: String, ticket: Option<SpawnTicket>) {
        self.inner.spawn_auto_approve(request_id, ticket);
    }

    async fn build_worktree(&self, req: PendingWorktreeRequest) -> Result<Session, String> {
        self.simulate_build().await;
        self.inner.build_worktree(req).await
    }

    async fn scratchpad_set_path(&self, path: String) -> Result<String, String> {
        self.inner.scratchpad_set_path(path).await
    }

    async fn worktree_count(&self, repo: std::path::PathBuf) -> Option<usize> {
        self.inner.worktree_count(repo).await
    }

    async fn approve_request(&self, request_id: &str) -> Result<Session, String> {
        self.inner.approve_request(request_id).await
    }

    fn resolve_request(&self, request_id: &str, outcome: RequestOutcome) {
        self.inner.resolve_request(request_id, outcome);
    }

    fn record_activity(&self, entry: ActivityEntry) {
        self.inner.record_activity(entry);
    }

    fn defer_activation(&self, activation: DeferredActivation) {
        self.inner.defer_activation(activation);
    }

    fn take_deferred(&self, session_id: &str) -> Option<DeferredActivation> {
        self.inner.take_deferred(session_id)
    }

    fn drain_deferred(&self) -> Vec<DeferredActivation> {
        self.inner.drain_deferred()
    }

    async fn create_session(&self, request: CreateSessionRequest) -> Result<Session, String> {
        let call = CreatedCall {
            workspace_id: request.input.workspace_id.clone(),
            name: request.input.name.clone(),
            agent: request.input.agent.as_str().to_string(),
            launch_options: request.input.launch_options.clone(),
            env_shells: request.input.env_shells.clone(),
            prompt: request.first_prompt.clone(),
        };
        self.created.lock().unwrap().push(call.clone());
        self.simulate_build().await;
        let scripted = self.create_fn.lock().unwrap();
        match scripted.as_ref() {
            Some(make) => make(&call),
            None => {
                let n = self.created.lock().unwrap().len();
                let mut row = session_row(&format!("created-{n}"), &call.workspace_id, &call.name);
                row.agent_id = call.agent.clone();
                Ok(row)
            }
        }
    }

    async fn resume_session(
        &self,
        session_id: &str,
        requester: Option<&str>,
        message: Option<String>,
    ) -> Result<Session, String> {
        self.resumed.lock().unwrap().push(ResumeCall {
            session_id: session_id.to_string(),
            requester: requester.map(str::to_string),
            message,
        });
        self.simulate_build().await;
        self.resume_script
            .lock()
            .unwrap()
            .pop_front()
            .unwrap_or_else(|| Ok(session_row(session_id, "W1", "resumed")))
    }

    async fn approve_request_gated(
        &self,
        request_id: &str,
        edits: ApproveEdits,
        ticket: Option<SpawnTicket>,
    ) -> Result<Session, String> {
        self.approved.lock().unwrap().push(ApproveCall {
            request_id: request_id.to_string(),
            edits,
            had_ticket: ticket.is_some(),
        });
        self.simulate_build().await;
        drop(ticket);
        self.approve_script
            .lock()
            .unwrap()
            .pop_front()
            .unwrap_or_else(|| Ok(session_row("approved-session", "W1", "approved")))
    }

    fn deny_request(&self, request_id: &str, denied_by: &str) -> Result<(), String> {
        self.denied
            .lock()
            .unwrap()
            .push((request_id.to_string(), denied_by.to_string()));
        Ok(())
    }

    async fn search_output(
        &self,
        session_id: &str,
        query: &str,
        case_sensitive: bool,
        limit: usize,
    ) -> Result<SearchOutput, SearchError> {
        self.searched.lock().unwrap().push(SearchCall {
            session_id: session_id.to_string(),
            query: query.to_string(),
            case_sensitive,
            limit,
        });
        self.search_script
            .lock()
            .unwrap()
            .pop_front()
            .unwrap_or(Ok(SearchOutput {
                matches: Vec::new(),
                truncated: false,
            }))
    }
}

pub(crate) struct ScriptedDelivery {
    reason: Mutex<Option<NotReady>>,
    pub pastes: Mutex<Vec<(String, String)>>,
    pub holds: Mutex<Vec<String>>,
    paste_error: Mutex<bool>,
    settle_with: Mutex<Option<bool>>,
    parked: Mutex<Option<SettleCallback>>,
}

impl ScriptedDelivery {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            reason: Mutex::new(None),
            pastes: Mutex::new(Vec::new()),
            holds: Mutex::new(Vec::new()),
            paste_error: Mutex::new(false),
            settle_with: Mutex::new(Some(true)),
            parked: Mutex::new(None),
        })
    }

    pub(crate) fn set_reason(&self, reason: Option<NotReady>) {
        *self.reason.lock().unwrap() = reason;
    }

    pub(crate) fn fail_paste(&self) {
        *self.paste_error.lock().unwrap() = true;
    }

    pub(crate) fn settle_with(&self, ok: bool) {
        *self.settle_with.lock().unwrap() = Some(ok);
    }

    pub(crate) fn park_settle(&self) {
        *self.settle_with.lock().unwrap() = None;
    }

    pub(crate) fn release_settle(&self, ok: bool) {
        if let Some(cb) = self.parked.lock().unwrap().take() {
            cb(ok);
        }
    }

    pub(crate) fn pastes(&self) -> Vec<(String, String)> {
        self.pastes.lock().unwrap().clone()
    }

    pub(crate) fn holds(&self) -> Vec<String> {
        self.holds.lock().unwrap().clone()
    }
}

impl SessionDelivery for ScriptedDelivery {
    fn wake_idle(&self, session_id: &str, note: &str, on_settled: SettleCallback) -> Result<()> {
        if *self.paste_error.lock().unwrap() {
            anyhow::bail!("paste failed");
        }
        self.pastes
            .lock()
            .unwrap()
            .push((session_id.to_string(), note.to_string()));
        let settle = *self.settle_with.lock().unwrap();
        match settle {
            Some(ok) => on_settled(ok),
            None => *self.parked.lock().unwrap() = Some(on_settled),
        }
        Ok(())
    }

    fn ready_for_wake(&self, _session_id: &str) -> Option<OwnerKey> {
        match *self.reason.lock().unwrap() {
            None | Some(NotReady::DraftDirty) => Some(OwnerKey::Completed),
            Some(_) => None,
        }
    }

    fn draft_clean(&self, _session_id: &str) -> bool {
        *self.reason.lock().unwrap() != Some(NotReady::DraftDirty)
    }

    fn not_ready_reason(&self, _session_id: &str) -> Option<NotReady> {
        *self.reason.lock().unwrap()
    }

    fn hold_wake(&self, session_id: &str, _owner: &OwnerKey) {
        self.holds.lock().unwrap().push(session_id.to_string());
    }

    fn emit(&self, _event: &str, _payload: Value) {}

    fn emit_handle(&self) -> EmitHandle {
        Box::new(|_, _| {})
    }
}

pub(crate) struct SlEnv {
    pub env: TestEnv,
    pub host: Arc<SlHost>,
    pub delivery: Arc<ScriptedDelivery>,
}

impl SlEnv {
    pub(crate) fn new(control: AgentControlConfig) -> Self {
        Self::with_config(Config {
            agent_control: control,
            agent_spawned_worktrees: crate::config::AgentWorktreesConfig {
                enabled: true,
                ..Default::default()
            },
            ..Config::default()
        })
    }

    pub(crate) fn with_config(cfg: Config) -> Self {
        let mut env = TestEnv::with_config(cfg);
        let host = SlHost::new(env.host.clone());
        let delivery = ScriptedDelivery::new();
        env.ctx.ctl.host = host.clone();
        env.ctx.delivery = delivery.clone();
        Self {
            env,
            host,
            delivery,
        }
    }

    pub(crate) fn ctx(&self) -> &DaemonContext {
        &self.env.ctx
    }

    pub(crate) fn fake(&self) -> &Arc<FakeHost> {
        &self.env.host
    }

    pub(crate) fn git_workspace(&self, id: &str) -> std::path::PathBuf {
        let repo = self.env.dir.path().join(format!("repo-{id}"));
        super::fake_host::init_git_repo(&repo);
        self.env
            .ctx
            .with_db(|db| db.create_workspace(id, id, &repo.to_string_lossy()))
            .unwrap();
        repo
    }

    pub(crate) fn plain_workspace(&self, id: &str) -> std::path::PathBuf {
        let dir = self.env.dir.path().join(format!("plain-{id}"));
        std::fs::create_dir_all(&dir).unwrap();
        self.env
            .ctx
            .with_db(|db| db.create_workspace(id, id, &dir.to_string_lossy()))
            .unwrap();
        dir
    }

    pub(crate) fn session(&self, id: &str, workspace_id: &str, name: &str) -> Session {
        self.env.seed_session(id, workspace_id, name)
    }

    pub(crate) fn session_with(
        &self,
        id: &str,
        workspace_id: &str,
        agent: &str,
        options: Option<LaunchOptions>,
    ) -> Session {
        let mut row = session_row(id, workspace_id, id);
        row.agent_id = agent.to_string();
        row.launch_options = options;
        self.env.ctx.with_db(|db| db.create_session(&row)).unwrap();
        row
    }

    pub(crate) fn make_live(&self, id: &str, agent: AgentId) {
        self.env.ctx.agents.register_session(id, agent);
        self.env.ctx.agents.mark_live(id, &format!("pty-{id}"));
    }

    pub(crate) fn pending_request(&self, id: &str, requester: &str, workspace_id: &str) {
        self.pending_request_of(id, requester, workspace_id, RequestKind::Create, None, None);
    }

    pub(crate) fn pending_request_of(
        &self,
        id: &str,
        requester: &str,
        workspace_id: &str,
        kind: RequestKind,
        preset: Option<&str>,
        startup_command: Option<&str>,
    ) {
        self.env
            .ctx
            .worktree_gate
            .insert_pending(PendingWorktreeRequest {
                settings_cwd: None,
                id: id.into(),
                kind,
                requesting_session: requester.into(),
                workspace_id: workspace_id.into(),
                repo_path: self.env.dir.path().join(format!("repo-{workspace_id}")),
                branch_name: Some("feature".into()),
                prompt: "do the thing".into(),
                agent: None,
                permission_preset: preset.map(String::from),
                startup_command: startup_command.map(String::from),
                allow_skip_in_cycle: false,
                launch_options: None,
                created_at: 0,
                timeout_secs: 3600,
            });
    }

    #[allow(dead_code)]
    pub(crate) fn set_control(&self, control: AgentControlConfig) {
        self.env.set_control(control);
    }

    pub(crate) async fn run(&self, caller: &CallerInfo, command: &str, args: Value) -> Value {
        super::execute(
            &self.env.ctx,
            caller,
            &json!({"command": command, "args": args}),
            cancel::CancelToken::never(),
        )
        .await
    }

    pub(crate) fn rows(&self) -> Vec<ActivityEntry> {
        self.env.rows()
    }

    pub(crate) fn prompt_json(&self, index: usize) -> Value {
        serde_json::to_value(&self.fake().confirm_prompts()[index]).unwrap()
    }
}

pub(crate) fn session_caller(id: &str) -> CallerInfo {
    CallerInfo {
        session: Some(id.into()),
        label: format!("agent {id}"),
        peer_pid: None,
    }
}

pub(crate) fn external() -> CallerInfo {
    CallerInfo {
        session: None,
        label: "external: zsh (pid 4242)".into(),
        peer_pid: Some(4242),
    }
}

pub(crate) fn reason(envelope: &Value) -> &str {
    envelope["error"]["reason"].as_str().unwrap_or_default()
}

pub(crate) fn bypass() -> Option<LaunchOptions> {
    Some(LaunchOptions {
        permission_preset: crate::models::PermissionPreset::Bypass,
        ..Default::default()
    })
}

pub(crate) fn details_of(prompt: &Value) -> Vec<(String, String)> {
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

pub(crate) fn detail<'a>(lines: &'a [(String, String)], label: &str) -> Option<&'a str> {
    lines
        .iter()
        .find(|(name, _)| name == label)
        .map(|(_, value)| value.as_str())
}

pub(crate) fn fill_auto_cap(sl: &SlEnv, sessions: usize) {
    use super::spawn_guard::{SpawnKind, SpawnRequest};
    for i in 0..sessions {
        let key = format!("filler-{i}");
        let ticket = sl
            .ctx()
            .ctl
            .spawn_guard
            .try_acquire_auto(
                &SpawnRequest {
                    caller_key: &key,
                    workspace_id: "W1",
                    kind: SpawnKind::Resume,
                    free_disk: 0,
                    worktree_count: None,
                    soft_cap: 0,
                    now: std::time::Instant::now(),
                },
                &|_| true,
            )
            .unwrap();
        ticket.register_session(&format!("auto-{i}"));
    }
}
