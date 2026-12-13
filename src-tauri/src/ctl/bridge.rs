use std::time::Duration;

use serde_json::Value;

use super::CtlError;
use super::cancel::CancelToken;
use super::host::{ConfirmOutcome, ConfirmPrompt, DeferredActivation};

pub type Emit = dyn Fn(&str, Value) + Send + Sync;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallOrigin {
    Normal,
    Replay,
}

#[derive(Default)]
pub struct CtlBridge {
    _state: (),
}

impl CtlBridge {
    pub fn random_id() -> u128 {
        unimplemented!("agent-control-foundation 4.4: random 128-bit id")
    }

    pub fn frontend_ready(&self) -> bool {
        unimplemented!("agent-control-foundation 4.4: ready_boot is some")
    }

    pub fn set_ready(&self, _boot_id: String) -> Vec<DeferredActivation> {
        unimplemented!("agent-control-foundation 4.4: store the boot id, drain the deferred queue")
    }

    pub fn reset(&self) {
        unimplemented!("agent-control-foundation 4.4: clear readiness, end every waiting entry")
    }

    pub async fn call(
        &self,
        _emit: &Emit,
        _command: &str,
        _args: Value,
        _timeout: Duration,
        _origin: CallOrigin,
    ) -> Result<Value, CtlError> {
        unimplemented!("agent-control-foundation 4.4: ctl:request and wait for ctl_respond")
    }

    pub async fn confirm(
        &self,
        _emit: &Emit,
        _prompt: ConfirmPrompt,
        _timeout: Duration,
        _cancel: &mut CancelToken,
    ) -> ConfirmOutcome {
        unimplemented!("agent-control-foundation 4.4: ctl:confirm, select reply, timeout, cancel")
    }

    pub fn respond(&self, _id: &str, _reply: Value) -> bool {
        unimplemented!(
            "agent-control-foundation 4.4: resolve the pending entry, ignore unknown ids"
        )
    }

    pub fn defer_activation(&self, _activation: DeferredActivation) {
        unimplemented!("agent-control-foundation 4.4: in-memory deferred queue")
    }

    pub fn take_deferred(&self, _session_id: &str) -> Option<DeferredActivation> {
        unimplemented!("agent-control-foundation 4.4: take one deferred entry")
    }

    pub fn drain_deferred(&self) -> Vec<DeferredActivation> {
        unimplemented!("agent-control-foundation 4.4: take every deferred entry")
    }
}

pub fn check_respond_origin(_label: &str) -> Result<(), String> {
    unimplemented!("agent-control-foundation 9.2: only the main webview may answer")
}

#[cfg(test)]
#[path = "bridge_tests.rs"]
mod tests;
