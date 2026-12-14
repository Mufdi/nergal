use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::Duration;

use serde_json::{Value, json};
use tokio::sync::oneshot;

use super::CtlError;
use super::cancel::CancelToken;
use super::host::{ConfirmOutcome, ConfirmPrompt, DeferredActivation};

pub type Emit = dyn Fn(&str, Value) + Send + Sync;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallOrigin {
    Normal,
    Replay,
}

enum Slot {
    Call(oneshot::Sender<Result<Value, CtlError>>),
    Confirm(oneshot::Sender<ConfirmOutcome>),
}

#[derive(Default)]
struct Inner {
    pending: HashMap<String, Slot>,
    ready_boot: Option<String>,
    deferred: Vec<DeferredActivation>,
}

/// Request/response channel to the webview. `ready_boot` is the only
/// readiness state: it is set by the webview and cleared on every page load.
#[derive(Default)]
pub struct CtlBridge {
    inner: Mutex<Inner>,
}

/// Shared with `src/lib/ctl/runRequest.ts`: a reason missing here turns into `frontend_error`.
fn frontend_reasons() -> &'static [String] {
    static REASONS: OnceLock<Vec<String>> = OnceLock::new();
    REASONS.get_or_init(|| {
        serde_json::from_str(include_str!("../../../src/lib/ctl/frontend-reasons.json"))
            .unwrap_or_default()
    })
}

fn unavailable() -> CtlError {
    CtlError::new("frontend_unavailable", "the Nergal window is not ready")
}

fn frontend_error(reply: &Value) -> CtlError {
    let error = &reply["error"];
    let reason = error["reason"]
        .as_str()
        .and_then(|reason| frontend_reasons().iter().find(|known| *known == reason))
        .map_or("frontend_error", String::as_str);
    let message = error["message"]
        .as_str()
        .unwrap_or("the window refused the command");
    CtlError::new(reason, message)
}

impl CtlBridge {
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// 128 random bits: a dialog id must not be guessable from the previous one.
    pub fn random_id() -> u128 {
        uuid::Uuid::new_v4().as_u128()
    }

    fn new_id() -> String {
        format!("{:032x}", Self::random_id())
    }

    pub fn frontend_ready(&self) -> bool {
        self.lock().ready_boot.is_some()
    }

    pub fn set_ready(&self, boot_id: String) -> Vec<DeferredActivation> {
        let mut inner = self.lock();
        inner.ready_boot = Some(boot_id);
        std::mem::take(&mut inner.deferred)
    }

    pub fn reset(&self) {
        let mut inner = self.lock();
        inner.ready_boot = None;
        for (_, slot) in inner.pending.drain() {
            match slot {
                Slot::Call(tx) => {
                    let _ = tx.send(Err(unavailable()));
                }
                Slot::Confirm(tx) => {
                    let _ = tx.send(ConfirmOutcome::Unavailable);
                }
            }
        }
    }

    pub async fn call(
        &self,
        emit: &Emit,
        command: &str,
        args: Value,
        timeout: Duration,
        _origin: CallOrigin,
    ) -> Result<Value, CtlError> {
        let id = Self::new_id();
        let (tx, rx) = oneshot::channel();
        {
            let mut inner = self.lock();
            if inner.ready_boot.is_none() {
                return Err(unavailable());
            }
            inner.pending.insert(id.clone(), Slot::Call(tx));
        }
        emit(
            "ctl:request",
            json!({"id": id, "command": command, "args": args}),
        );
        tokio::select! {
            reply = rx => reply.unwrap_or_else(|_| Err(unavailable())),
            () = tokio::time::sleep(timeout) => {
                self.lock().pending.remove(&id);
                Err(CtlError::new(
                    "frontend_timeout",
                    format!("the window did not answer `{command}` in time"),
                ))
            }
        }
    }

    pub async fn confirm(
        &self,
        emit: &Emit,
        prompt: ConfirmPrompt,
        timeout: Duration,
        cancel: &mut CancelToken,
    ) -> ConfirmOutcome {
        let id = Self::new_id();
        let (tx, rx) = oneshot::channel();
        {
            let mut inner = self.lock();
            if inner.ready_boot.is_none() {
                return ConfirmOutcome::Unavailable;
            }
            inner.pending.insert(id.clone(), Slot::Confirm(tx));
        }
        emit(
            "ctl:confirm",
            json!({
                "id": id,
                "caller_label": prompt.caller_label,
                "command": prompt.command,
                "args_pretty": prompt.args_pretty,
                "why": prompt.why,
                "details": prompt.details,
            }),
        );
        let outcome = tokio::select! {
            reply = rx => return reply.unwrap_or(ConfirmOutcome::Unavailable),
            () = tokio::time::sleep(timeout) => ConfirmOutcome::TimedOut,
            () = cancel.cancelled() => ConfirmOutcome::Cancelled,
        };
        self.lock().pending.remove(&id);
        emit("ctl:confirm-cancel", json!({"id": id}));
        outcome
    }

    /// Returns false for an id that is unknown, answered, expired or reset.
    pub fn respond(&self, id: &str, reply: Value) -> bool {
        let Some(slot) = self.lock().pending.remove(id) else {
            return false;
        };
        match slot {
            Slot::Call(tx) => {
                let answer = if reply["ok"] == Value::Bool(true) {
                    Ok(reply["result"].clone())
                } else {
                    Err(frontend_error(&reply))
                };
                let _ = tx.send(answer);
            }
            Slot::Confirm(tx) => {
                let outcome = if reply["allow"] == Value::Bool(true) {
                    ConfirmOutcome::Allow
                } else {
                    ConfirmOutcome::Deny
                };
                let _ = tx.send(outcome);
            }
        }
        true
    }

    pub fn defer_activation(&self, activation: DeferredActivation) {
        self.lock().deferred.push(activation);
    }

    pub fn take_deferred(&self, session_id: &str) -> Option<DeferredActivation> {
        let mut inner = self.lock();
        let at = inner
            .deferred
            .iter()
            .position(|entry| entry.session.id == session_id)?;
        Some(inner.deferred.remove(at))
    }

    pub fn drain_deferred(&self) -> Vec<DeferredActivation> {
        std::mem::take(&mut self.lock().deferred)
    }
}

/// A child webview (the browser panel) must never answer a dialog.
pub fn check_respond_origin(label: &str) -> Result<(), String> {
    if label == "main" {
        Ok(())
    } else {
        Err("only the main window may answer".to_string())
    }
}

#[cfg(test)]
#[path = "bridge_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "bridge_reasons_tests.rs"]
mod reasons_tests;
