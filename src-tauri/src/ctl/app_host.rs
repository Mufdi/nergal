use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use serde_json::Value;
use tauri::{AppHandle, Emitter, Manager};

use super::CtlError;
use super::activity;
use super::auto_approve::run_auto_approve_checked;
use super::bridge::{CallOrigin, CtlBridge};
use super::cancel::CancelToken;
use super::commands::session::replay_deferred;
use super::host::{
    ConfirmOutcome, ConfirmPrompt, CreateSessionRequest, CtlHost, DeferredActivation,
    RequestOutcome,
};
use super::spawn_guard::SpawnTicket;
use crate::config::ConfigHandle;
use crate::db::{ActivityEntry, SharedDb};
use crate::mcp::delivery::{AppBridge, SessionDelivery};
use crate::mcp::worktree_sessions::{
    ApproveDeps, ApproveEdits, BuildStamp, PendingWorktreeRequest, RequestKind, ResumeDelivery,
    WorktreeGateState, approve_worktree_core, build_worktree_session, config_agent_resolver,
    deny_worktree_core, notify_outcome, resume_blocked_reason, resume_session_core,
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

    async fn approve(
        &self,
        request_id: &str,
        edits: ApproveEdits,
        require_feature_flag: bool,
    ) -> Result<Session, String> {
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
            approve_worktree_core(deps, &id, edits, require_feature_flag)
        })
        .await
        .map_err(|e| format!("approval task failed: {e}"))?
    }

    fn emitter(&self) -> impl Fn(&str, Value) + Send + Sync + use<> {
        let app = self.app.clone();
        move |event: &str, payload: Value| {
            let sent = if main_window_only(event) {
                app.emit_to(MAIN_WINDOW, event, payload)
            } else {
                app.emit(event, payload)
            };
            if let Err(e) = sent {
                tracing::warn!("ctl emit {event} failed: {e}");
            }
        }
    }
}

const MAIN_WINDOW: &str = "main";

/// Requests, dialogs and the activity feed carry what an agent sends (prompts, env shell
/// commands, argument summaries) and session ids; a broadcast would hand them to every webview,
/// remote browser content included.
pub(crate) fn main_window_only(event: &str) -> bool {
    event.starts_with("ctl:request")
        || event.starts_with("ctl:confirm")
        || event == "ctl:activity"
        || event == "ctl:switch-changed"
        || event == "ctl:notice"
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
            let gate = host.app.state::<WorktreeGateState>();
            let db = host.app.state::<SharedDb>();
            let read_target = |id: &str| match db.lock() {
                Ok(guard) => guard.find_session(id),
                Err(_) => Err(anyhow::anyhow!("database lock poisoned")),
            };
            run_auto_approve_checked(
                &host,
                &ConfigHandle::app(),
                &gate,
                &request_id,
                &read_target,
                ticket,
            )
            .await;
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
        self.approve(request_id, ApproveEdits::default(), false)
            .await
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

    async fn open_branch_session(
        &self,
        workspace_id: String,
        branch: String,
    ) -> Result<Session, String> {
        let app = self.app.clone();
        tauri::async_runtime::spawn_blocking(move || {
            let db = app.state::<SharedDb>();
            let agents = app.state::<crate::agents::state::AgentRuntimeState>();
            let plan_watcher = app.state::<crate::agents::claude_code::plan::SharedPlanWatcher>();
            let agent_id = crate::agents::AgentId::claude_code();
            let capabilities =
                crate::commands::capabilities_for_agent_id(&agents, agent_id.as_str());
            let ts = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs();
            let (session, repo) = crate::commands::open_branch_session_core(
                &db,
                &workspace_id,
                &branch,
                ts,
                capabilities,
            )?;
            agents.register_session(&session.id, agent_id);
            crate::commands::extend_plan_watcher_for_session(
                &agents,
                &plan_watcher,
                &session,
                &repo,
            );
            Ok(session)
        })
        .await
        .map_err(|e| format!("branch session task failed: {e}"))?
    }

    async fn cleanup_merged_session(
        &self,
        session_id: String,
    ) -> Result<crate::commands::CleanupResult, String> {
        let app = self.app.clone();
        tauri::async_runtime::spawn_blocking(move || {
            let db = app.state::<SharedDb>();
            let agents = app.state::<crate::agents::state::AgentRuntimeState>();
            crate::commands::cleanup_merged_session_core(
                &db,
                &agents,
                &crate::commands::AppCleanupEffects(app.clone()),
                &session_id,
            )
        })
        .await
        .map_err(|e| format!("cleanup task failed: {e}"))?
    }

    async fn create_session(&self, request: CreateSessionRequest) -> Result<Session, String> {
        let app = self.app.clone();
        tauri::async_runtime::spawn_blocking(move || {
            let db = app.state::<SharedDb>();
            let agents = app.state::<crate::agents::state::AgentRuntimeState>();
            let plan_watcher = app.state::<crate::agents::claude_code::plan::SharedPlanWatcher>();
            let pty = app.state::<crate::pty::PtyManager>();
            let session =
                crate::commands::create_session_core(&db, &agents, &plan_watcher, request.input)?;
            if let Some(prompt) = request.first_prompt {
                crate::pty::queue_session_prompt_inner(
                    &pty,
                    session.id.clone(),
                    crate::mcp::delivery::sanitize_for_pty(&prompt),
                )?;
            }
            Ok(session)
        })
        .await
        .map_err(|e| format!("session create task failed: {e}"))?
    }

    async fn resume_session(
        &self,
        session_id: &str,
        requester: Option<&str>,
        message: Option<String>,
    ) -> Result<Session, String> {
        let app = self.app.clone();
        let target = session_id.to_string();
        let requester = requester.unwrap_or("ctl").to_string();
        tauri::async_runtime::spawn_blocking(move || {
            let db = app.state::<SharedDb>();
            let agents = app.state::<crate::agents::state::AgentRuntimeState>();
            let plan_watcher = app.state::<crate::agents::claude_code::plan::SharedPlanWatcher>();
            let pty = app.state::<crate::pty::PtyManager>();
            let delivery = AppBridge::new(app.clone());
            let (is_live, has_pty) = pty.resume_block_state(&agents, &target);
            if let Some(reason) = resume_blocked_reason(is_live, has_pty) {
                return Err(reason);
            }
            let request = PendingWorktreeRequest {
                settings_cwd: None,
                id: uuid::Uuid::new_v4().to_string(),
                kind: RequestKind::Resume {
                    target_session_id: target.clone(),
                },
                requesting_session: requester,
                workspace_id: String::new(),
                repo_path: PathBuf::new(),
                branch_name: None,
                prompt: message.unwrap_or_default(),
                agent: None,
                permission_preset: None,
                startup_command: None,
                allow_skip_in_cycle: false,
                launch_options: None,
                created_at: 0,
                timeout_secs: 0,
            };
            let cross = crate::config::Config::load().cross_session;
            let (session, payload) =
                resume_session_core(&request, &target, None, &cross, &db, &agents, &plan_watcher)?;
            match payload {
                ResumeDelivery::LaunchText(text) => {
                    crate::pty::queue_session_prompt_inner(&pty, session.id.clone(), text)?;
                }
                ResumeDelivery::Stored { thread_id } => {
                    let thread = db.lock().ok().and_then(|guard| {
                        guard.get_cross_session_thread(&thread_id).ok().flatten()
                    });
                    delivery.emit(
                        "crossmsg:new",
                        crate::mcp::messaging::crossmsg_new_payload_or_fallback(
                            thread.as_ref(),
                            &thread_id,
                            &request.requesting_session,
                            &session.id,
                        ),
                    );
                }
                ResumeDelivery::Nothing => {}
            }
            Ok(session)
        })
        .await
        .map_err(|e| format!("resume task failed: {e}"))?
    }

    async fn approve_request_gated(
        &self,
        request_id: &str,
        edits: ApproveEdits,
        ticket: Option<SpawnTicket>,
    ) -> Result<Session, String> {
        let session = self.approve(request_id, edits, true).await?;
        if let Some(ticket) = &ticket {
            ticket.register_session(&session.id);
        }
        Ok(session)
    }

    fn deny_request(&self, request_id: &str, denied_by: &str) -> Result<(), String> {
        let gate = self.app.state::<WorktreeGateState>();
        let agents = self.app.state::<crate::agents::state::AgentRuntimeState>();
        deny_worktree_core(
            &gate,
            &AppBridge::new(self.app.clone()),
            &agents,
            request_id,
            Some(denied_by),
        )
    }

    async fn search_output(
        &self,
        session_id: &str,
        query: &str,
        case_sensitive: bool,
        limit: usize,
    ) -> Result<crate::pty::SearchOutput, crate::pty::SearchError> {
        let pty = self.app.state::<crate::pty::PtyManager>();
        crate::pty::terminal_search_core(&pty, session_id, query, case_sensitive, limit).await
    }
}

#[cfg(test)]
mod main_window_tests {
    use super::main_window_only;

    #[test]
    fn requests_and_dialogs_go_to_the_main_window_only() {
        for event in [
            "ctl:request",
            "ctl:confirm",
            "ctl:confirm-cancel",
            "ctl:activity",
            "ctl:switch-changed",
            "ctl:notice",
        ] {
            assert!(main_window_only(event), "{event}");
        }
    }

    #[test]
    fn the_config_event_still_broadcasts() {
        assert!(!main_window_only("config:changed"));
    }
}
