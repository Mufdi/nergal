use serde_json::Value;

use crate::ctl::CtlError;
use crate::mcp::{CallerInfo, DaemonContext};

/// The switches the user confirmed in a dialog; empty when no dialog was needed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AuthorizedOn {
    pub enabled: bool,
    pub free_mode: bool,
}

pub fn status(_ctx: &DaemonContext) -> Value {
    unimplemented!("agent-control-foundation 6.5: both switches")
}

pub fn set(
    _ctx: &DaemonContext,
    _caller: &CallerInfo,
    _args: &Value,
    _authorized: AuthorizedOn,
) -> Result<Value, CtlError> {
    unimplemented!(
        "agent-control-foundation 6.5: locked write, recompute false-to-true set, emit ctl:switch-changed"
    )
}

#[cfg(test)]
#[path = "agent_control_tests.rs"]
mod tests;
