use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use serde_json::Value;
use tauri::{AppHandle, Emitter, Manager};

use super::CtlError;
use super::activity;
use super::auto_approve::run_auto_approve;
use super::bridge::{CallOrigin, CtlBridge};
use super::cancel::CancelToken;
use super::commands::session::replay_deferred;
use super::host::{ConfirmOutcome, ConfirmPrompt, CtlHost, DeferredActivation, RequestOutcome};
use super::spawn_guard::SpawnTicket;
use crate::config::ConfigHandle;
use crate::db::{ActivityEntry, SharedDb};
use crate::mcp::delivery::AppBridge;
use crate::mcp::worktree_sessions::{
    ApproveDeps, ApproveEdits, BuildStamp, PendingWorktreeRequest, RequestKind, WorktreeGateState,
    approve_worktree_core, build_worktree_session, config_agent_resolver, notify_outcome,
    refresh_resume_escalation,
};
use crate::models::Session;

#[derive(Clone)]
pub struct AppCtlHost {
    app: AppHandle,
    bridge: Arc<CtlBridge>,
}

impl AppCtlHost {
    pub fn new(app: AppHandle, bridge: Arc<CtlBridge>) -> Self {
        Self { app, bridge }
    }

    fn emitter(&self) -> impl Fn(&str, Value) + Send + Sync + use<> {
        let app = self.app.clone();
        move |event: &str, payload: Value| {
            if let Err(e) = app.emit(event, payload) {
                tracing::warn!("ctl emit {event} failed: {e}");
            }
        }
    }
}

#[async_trait]
impl CtlHost for AppCtlHost {
    fn frontend_ready(&self) -> bool {
        self.bridge.frontend_ready()
    }

    async fn frontend_call(
        &self,
        command: &str,
        args: Value,
        timeout: Duration,
    ) -> Result<Value, CtlError> {
        let emit = self.emitter();
        let answer = self
            .bridge
            .call(&emit, command, args, timeout, CallOrigin::Normal)
            .await;
        if answer.is_ok() {
            let host = self.clone();
            tauri::async_runtime::spawn(async move {
                let db = host.app.state::<SharedDb>();
                replay_deferred(&host, &db).await;
            });
        }
        answer
    }

    async fn frontend_call_replay(
        &self,
        command: &str,
        args: Value,
        timeout: Duration,
    ) -> Result<Value, CtlError> {
        let emit = self.emitter();
        self.bridge
            .call(&emit, command, args, timeout, CallOrigin::Replay)
            .await
    }

    async fn confirm(
        &self,
        prompt: ConfirmPrompt,
        timeout: Duration,
        cancel: &mut CancelToken,
    ) -> ConfirmOutcome {
        let emit = self.emitter();
        self.bridge.confirm(&emit, prompt, timeout, cancel).await
    }

    fn emit(&self, event: &str, payload: Value) {
        (self.emitter())(event, payload);
    }

    fn spawn_auto_approve(&self, request_id: String, ticket: Option<SpawnTicket>) {
        let host = self.clone();
        tauri::async_runtime::spawn(async move {
            let request = host
                .app
                .state::<WorktreeGateState>()
                .get_auto_inflight(&request_id);
            let Some(mut request) = request else {
                return;
            };
            if let RequestKind::Resume { target_session_id } = &request.kind {
                let db = host.app.state::<SharedDb>();
                let stored = db
                    .lock()
                    .ok()
                    .and_then(|g| g.find_session(target_session_id).ok().flatten())
                    .and_then(|session| session.launch_options);
                refresh_resume_escalation(&mut request, stored.as_ref());
            }
            run_auto_approve(&host, &ConfigHandle::app(), &request, ticket).await;
        });
    }

    async fn build_worktree(&self, req: PendingWorktreeRequest) -> Result<Session, String> {
        let app = self.app.clone();
        tauri::async_runtime::spawn_blocking(move || {
            let db = app.state::<SharedDb>();
            let agents = app.state::<crate::agents::state::AgentRuntimeState>();
            let plan_watcher = app.state::<crate::agents::claude_code::plan::SharedPlanWatcher>();
            let pty = app.state::<crate::pty::PtyManager>();
            let resolver = config_agent_resolver(crate::config::Config::load());
            let (session, prompt) = build_worktree_session(
                &req,
                None,
                None,
                None,
                None,
                &db,
                &agents,
                &plan_watcher,
                BuildStamp::next(),
                &*resolver,
            )?;
            if !prompt.trim().is_empty() {
                crate::pty::queue_session_prompt_inner(&pty, session.id.clone(), prompt)?;
            }
            Ok(session)
        })
        .await
        .map_err(|e| format!("worktree build task failed: {e}"))?
    }

    async fn scratchpad_set_path(&self, path: String) -> Result<String, String> {
        let app = self.app.clone();
        tauri::async_runtime::spawn_blocking(move || {
            let state = app.state::<crate::scratchpad::commands::ScratchpadState>();
            crate::scratchpad::commands::scratchpad_set_path_with(
                &ConfigHandle::app(),
                &state,
                app.clone(),
                path,
            )
        })
        .await
        .map_err(|e| format!("scratchpad task failed: {e}"))?
    }

    async fn worktree_count(&self, repo: PathBuf) -> Option<usize> {
        tauri::async_runtime::spawn_blocking(move || {
            crate::worktree::list_worktrees(&repo).ok().map(|w| w.len())
        })
        .await
        .ok()
        .flatten()
    }

    async fn approve_request(&self, request_id: &str) -> Result<Session, String> {
        let app = self.app.clone();
        let id = request_id.to_string();
        tauri::async_runtime::spawn_blocking(move || {
            let gate = app.state::<WorktreeGateState>();
            let db = app.state::<SharedDb>();
            let agents = app.state::<crate::agents::state::AgentRuntimeState>();
            let plan_watcher = app.state::<crate::agents::claude_code::plan::SharedPlanWatcher>();
            let pty = app.state::<crate::pty::PtyManager>();
            let delivery = AppBridge::new(app.clone());
            let config = crate::config::Config::load();
            let deps = ApproveDeps {
                gate: &gate,
                db: &db,
                agents: &agents,
                plan_watcher: &plan_watcher,
                pty: &pty,
                delivery: &delivery,
                agent_worktrees: config.agent_spawned_worktrees.clone(),
                cross_session: config.cross_session.clone(),
                resolve_agent: config_agent_resolver(config),
            };
            approve_worktree_core(deps, &id, ApproveEdits::default(), false)
        })
        .await
        .map_err(|e| format!("approval task failed: {e}"))?
    }

    fn resolve_request(&self, request_id: &str, outcome: RequestOutcome) {
        let gate = self.app.state::<WorktreeGateState>();
        let Some(requester) = gate
            .get_auto_inflight(request_id)
            .map(|req| req.requesting_session)
        else {
            return;
        };
        gate.resolve(request_id, outcome.clone());
        let agents = self.app.state::<crate::agents::state::AgentRuntimeState>();
        notify_outcome(
            &gate,
            &AppBridge::new(self.app.clone()),
            &agents,
            &requester,
            request_id,
            &outcome,
        );
    }

    fn record_activity(&self, entry: ActivityEntry) {
        let db = self.app.state::<SharedDb>();
        let entry = super::auto_approve::name_caller(entry, &|id| {
            db.lock()
                .ok()
                .and_then(|guard| guard.find_session(id).ok().flatten())
                .map(|session| session.name)
        });
        activity::record(&db, self, entry);
    }

    fn defer_activation(&self, activation: DeferredActivation) {
        self.bridge.defer_activation(activation);
    }

    fn take_deferred(&self, session_id: &str) -> Option<DeferredActivation> {
        self.bridge.take_deferred(session_id)
    }

    fn drain_deferred(&self) -> Vec<DeferredActivation> {
        self.bridge.drain_deferred()
    }
}
