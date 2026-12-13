use std::time::Duration;

use serde_json::json;

use super::host::{Activation, ActivationKind, CtlHost, DeferredActivation};
use super::spawn_guard::SpawnTicket;
use crate::config::ConfigHandle;
use crate::db::ActivityEntry;
use crate::mcp::worktree_sessions::{
    NO_LONGER_PENDING, PendingWorktreeRequest, RequestKind, WorktreeRequestState, escalation_inputs,
};
use crate::models::Session;

const ACTIVATE_ATTEMPTS: usize = 2;
const ACTIVATE_WAIT: Duration = Duration::from_secs(5);
const ACTIVATE_GAP: Duration = Duration::from_secs(1);

pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}

fn activity(req: &PendingWorktreeRequest, free_mode: bool, error: Option<&str>) -> ActivityEntry {
    let escalated = escalation_inputs(req);
    ActivityEntry {
        id: 0,
        ts_ms: now_ms(),
        transport: "mcp".into(),
        caller_kind: "session".into(),
        caller_session_id: Some(req.requesting_session.clone()),
        caller_label: crate::ctl::redact::bounded_label(&req.requesting_session),
        command: "worktree.auto-approve".into(),
        args_summary: json!({
            "request_id": req.id,
            "kind": match req.kind {
                RequestKind::Create => "create",
                RequestKind::Resume { .. } => "resume",
            },
        })
        .to_string(),
        destructive: escalated,
        confirmation: if escalated && free_mode {
            "free_mode"
        } else {
            "not_needed"
        }
        .into(),
        outcome: if error.is_some() { "error" } else { "ok" }.into(),
        error_reason: error.map(crate::ctl::redact::bounded_command),
        duration_ms: 0,
    }
}

/// The activity row is built where only the session id is at hand; the name is what the
/// user recognizes in the toast and in the log.
pub fn name_caller(
    mut entry: ActivityEntry,
    lookup: &dyn Fn(&str) -> Option<String>,
) -> ActivityEntry {
    if let Some(id) = entry.caller_session_id.as_deref()
        && entry.caller_label == crate::ctl::redact::bounded_label(id)
        && let Some(name) = lookup(id)
    {
        entry.caller_label = crate::ctl::redact::bounded_label(&name);
    }
    entry
}

/// Runs an auto-approved request to the end. The switches are re-read right
/// before the build: the user may have turned them off since the tool call.
pub async fn run_auto_approve(
    host: &dyn CtlHost,
    config: &ConfigHandle,
    req: &PendingWorktreeRequest,
    ticket: Option<SpawnTicket>,
) {
    let control = config.load_read_only().agent_control;
    if !(control.enabled && (control.free_mode || !escalation_inputs(req))) {
        let reason = if control.enabled {
            "auto-approval conditions changed before build"
        } else {
            "agent control disabled before build"
        };
        host.resolve_request(
            &req.id,
            WorktreeRequestState::Failed {
                reason: reason.to_string(),
            },
        );
        host.record_activity(activity(req, control.free_mode, Some(reason)));
        return;
    }

    match host.approve_request(&req.id).await {
        Ok(session) => {
            let kind = match req.kind {
                RequestKind::Create => ActivationKind::Create,
                RequestKind::Resume { .. } => ActivationKind::Resume,
            };
            if let Some(ticket) = &ticket {
                ticket.register_session(&session.id);
            }
            activate_with_retry(host, &session, kind).await;
            host.record_activity(activity(req, control.free_mode, None));
        }
        Err(reason) if reason == NO_LONGER_PENDING => {}
        Err(reason) => {
            host.resolve_request(
                &req.id,
                WorktreeRequestState::Failed {
                    reason: reason.clone(),
                },
            );
            host.record_activity(activity(req, control.free_mode, Some(&reason)));
        }
    }
    drop(ticket);
}

pub async fn activate_with_retry(
    host: &dyn CtlHost,
    session: &Session,
    kind: ActivationKind,
) -> Activation {
    activate_placed(host, session, kind, "focused").await
}

/// Two attempts while the webview stays ready; after that the activation is
/// queued so it still opens when the webview next reports ready.
pub async fn activate_placed(
    host: &dyn CtlHost,
    session: &Session,
    kind: ActivationKind,
    placement: &str,
) -> Activation {
    let args = json!({"session": session, "kind": kind, "placement": placement});
    for attempt in 0..ACTIVATE_ATTEMPTS {
        if !host.frontend_ready() {
            break;
        }
        if host
            .frontend_call("session.activate-new", args.clone(), ACTIVATE_WAIT)
            .await
            .is_ok()
        {
            return Activation::Opened;
        }
        if attempt + 1 < ACTIVATE_ATTEMPTS {
            tokio::time::sleep(ACTIVATE_GAP).await;
        }
    }
    host.defer_activation(DeferredActivation {
        session: session.clone(),
        kind,
    });
    Activation::Deferred
}

#[cfg(test)]
#[path = "auto_approve_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "auto_approve_error_tests.rs"]
mod error_tests;
