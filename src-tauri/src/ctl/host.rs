use std::path::PathBuf;
use std::time::Duration;

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::CtlError;
use super::cancel::CancelToken;
use super::spawn_guard::SpawnTicket;
use crate::db::ActivityEntry;
use crate::mcp::worktree_sessions::{PendingWorktreeRequest, WorktreeRequestState};
use crate::models::Session;

pub type RequestOutcome = WorktreeRequestState;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfirmOutcome {
    Allow,
    Deny,
    TimedOut,
    Cancelled,
    Unavailable,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DetailLine {
    pub label: String,
    pub value: String,
    /// Text the user must be able to read in full, shown in a scrollable block.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub block: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConfirmPrompt {
    pub caller_label: String,
    pub command: String,
    pub args_pretty: String,
    pub why: String,
    #[serde(default)]
    pub details: Vec<DetailLine>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActivationKind {
    Create,
    Resume,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Activation {
    Opened,
    Deferred,
}

#[derive(Debug, Clone)]
pub struct DeferredActivation {
    pub session: Session,
    pub kind: ActivationKind,
}

pub struct CreateSessionRequest {
    pub input: crate::commands::CreateSessionInput,
    pub first_prompt: Option<String>,
}

#[async_trait]
pub trait CtlHost: Send + Sync {
    fn frontend_ready(&self) -> bool;
    async fn frontend_call(
        &self,
        command: &str,
        args: Value,
        timeout: Duration,
    ) -> Result<Value, CtlError>;
    async fn frontend_call_replay(
        &self,
        command: &str,
        args: Value,
        timeout: Duration,
    ) -> Result<Value, CtlError>;
    async fn confirm(
        &self,
        prompt: ConfirmPrompt,
        timeout: Duration,
        cancel: &mut CancelToken,
    ) -> ConfirmOutcome;
    fn emit(&self, event: &str, payload: Value);
    fn spawn_auto_approve(&self, request_id: String, ticket: Option<SpawnTicket>);
    async fn build_worktree(&self, req: PendingWorktreeRequest) -> Result<Session, String>;
    async fn scratchpad_set_path(&self, path: String) -> Result<String, String>;
    async fn worktree_count(&self, repo: PathBuf) -> Option<usize>;
    async fn approve_request(&self, request_id: &str) -> Result<Session, String>;
    fn resolve_request(&self, request_id: &str, outcome: RequestOutcome);
    fn record_activity(&self, entry: ActivityEntry);
    fn defer_activation(&self, activation: DeferredActivation);
    fn take_deferred(&self, session_id: &str) -> Option<DeferredActivation>;
    fn drain_deferred(&self) -> Vec<DeferredActivation>;

    async fn create_session(&self, _request: CreateSessionRequest) -> Result<Session, String> {
        Err("no app".into())
    }

    async fn resume_session(
        &self,
        _session_id: &str,
        _requester: Option<&str>,
        _message: Option<String>,
    ) -> Result<Session, String> {
        Err("no app".into())
    }

    async fn approve_request_gated(
        &self,
        _request_id: &str,
        _edits: crate::mcp::worktree_sessions::ApproveEdits,
        _ticket: Option<SpawnTicket>,
    ) -> Result<Session, String> {
        Err("no app".into())
    }

    fn deny_request(&self, _request_id: &str, _denied_by: &str) -> Result<(), String> {
        Err("no app".into())
    }

    async fn open_branch_session(
        &self,
        _workspace_id: String,
        _branch: String,
    ) -> Result<Session, String> {
        Err("no app".into())
    }

    async fn cleanup_merged_session(
        &self,
        _session_id: String,
    ) -> Result<crate::commands::CleanupResult, String> {
        Err("no app".into())
    }

    async fn search_output(
        &self,
        _session_id: &str,
        _query: &str,
        _case_sensitive: bool,
        _limit: usize,
    ) -> Result<crate::pty::SearchOutput, crate::pty::SearchError> {
        Err(crate::pty::SearchError::NotLive)
    }
}

fn unavailable() -> CtlError {
    CtlError::new("frontend_unavailable", "the Nergal window is not ready")
}

pub struct NoopHost;

#[async_trait]
impl CtlHost for NoopHost {
    fn frontend_ready(&self) -> bool {
        false
    }

    async fn frontend_call(&self, _: &str, _: Value, _: Duration) -> Result<Value, CtlError> {
        Err(unavailable())
    }

    async fn frontend_call_replay(
        &self,
        _: &str,
        _: Value,
        _: Duration,
    ) -> Result<Value, CtlError> {
        Err(unavailable())
    }

    async fn confirm(&self, _: ConfirmPrompt, _: Duration, _: &mut CancelToken) -> ConfirmOutcome {
        ConfirmOutcome::Unavailable
    }

    fn emit(&self, _: &str, _: Value) {}

    fn spawn_auto_approve(&self, _: String, _: Option<SpawnTicket>) {}

    async fn build_worktree(&self, _: PendingWorktreeRequest) -> Result<Session, String> {
        Err("no app".into())
    }

    async fn scratchpad_set_path(&self, _: String) -> Result<String, String> {
        Err("no app".into())
    }

    async fn worktree_count(&self, _: PathBuf) -> Option<usize> {
        None
    }

    async fn approve_request(&self, _: &str) -> Result<Session, String> {
        Err("no app".into())
    }

    fn resolve_request(&self, _: &str, _: RequestOutcome) {}

    fn record_activity(&self, _: ActivityEntry) {}

    fn defer_activation(&self, _: DeferredActivation) {}

    fn take_deferred(&self, _: &str) -> Option<DeferredActivation> {
        None
    }

    fn drain_deferred(&self) -> Vec<DeferredActivation> {
        Vec::new()
    }
}
