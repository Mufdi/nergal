pub mod activity;
pub mod authorize;
pub mod auto_approve;
pub mod bridge;
pub mod caller;
pub mod cancel;
pub mod client;
pub mod commands;
pub mod confirm_gate;
pub mod coverage;
pub mod host;
pub mod redact;
pub mod registry;
pub mod schema;
pub mod spawn_guard;

#[cfg(test)]
pub(crate) mod fake_host;

use std::sync::Arc;
use std::time::Duration;

use serde_json::Value;

use crate::config::ConfigHandle;
use crate::mcp::{CallerInfo, DaemonContext};

pub const CONFIRM_TIMEOUT: Duration = Duration::from_secs(90);

#[derive(Debug, Clone, PartialEq)]
pub struct CtlError {
    pub reason: &'static str,
    pub message: String,
    pub hint: Option<String>,
}

impl CtlError {
    pub fn new(reason: &'static str, message: impl Into<String>) -> Self {
        Self {
            reason,
            message: message.into(),
            hint: None,
        }
    }

    pub fn with_hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }
}

#[derive(Clone)]
pub struct CtlRuntime {
    pub host: Arc<dyn host::CtlHost>,
    pub config: ConfigHandle,
    pub proc_info: Arc<dyn caller::ProcInfo>,
    pub confirm_gate: Arc<confirm_gate::ConfirmGate>,
    pub spawn_guard: Arc<spawn_guard::SpawnGuard>,
}

impl CtlRuntime {
    pub fn new(
        host: Arc<dyn host::CtlHost>,
        config: ConfigHandle,
        proc_info: Arc<dyn caller::ProcInfo>,
    ) -> Self {
        Self {
            host,
            config,
            proc_info,
            confirm_gate: Arc::new(confirm_gate::ConfirmGate::default()),
            spawn_guard: Arc::new(spawn_guard::SpawnGuard::default()),
        }
    }

    pub fn for_tests(
        host: Arc<dyn host::CtlHost>,
        config: ConfigHandle,
        proc_info: Arc<dyn caller::ProcInfo>,
    ) -> Self {
        Self::new(host, config, proc_info)
    }

    pub fn headless() -> Self {
        Self::new(
            Arc::new(host::NoopHost),
            ConfigHandle::app(),
            caller::default_proc_info(),
        )
    }
}

/// Runs one `nergal/ctl` call and returns the JSON envelope
/// (`{ok, command, result}` or `{ok:false, command, error:{reason,message,hint}}`).
pub async fn execute(
    _ctx: &DaemonContext,
    _caller: &CallerInfo,
    _params: &Value,
    _cancel: cancel::CancelToken,
) -> Value {
    unimplemented!(
        "agent-control-foundation 7.5: lookup, validate, decide, precheck, admit, confirm, run, record"
    )
}

#[cfg(test)]
#[path = "execute_tests.rs"]
mod execute_tests;
