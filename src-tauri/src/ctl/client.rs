use std::path::Path;

use serde_json::Value;

pub const DEFAULT_TIMEOUT_SECS: u64 = 100;

#[derive(Debug, Clone, PartialEq)]
pub struct CtlInvocation {
    pub command: String,
    pub args: Value,
    pub json: bool,
    pub timeout_secs: u64,
    pub help_topic: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsageError(pub String);

pub fn parse_ctl_argv(_argv: &[String]) -> Result<CtlInvocation, UsageError> {
    unimplemented!("agent-control-foundation 8.2: one left-to-right scan of the raw tail")
}

/// 0 ok, 1 command error, 2 usage, 3 app not running or outdated, 4 refusal.
pub fn exit_code(_envelope: &Value) -> i32 {
    unimplemented!("agent-control-foundation 8.2: map the envelope reason to an exit code")
}

pub fn usage_envelope(_err: &UsageError) -> Value {
    unimplemented!("agent-control-foundation 8.2: {{ok:false, error:{{reason:usage}}}}")
}

/// Sends one invocation to the daemon at `socket` and returns the envelope to print.
pub async fn run_invocation(
    _inv: &CtlInvocation,
    _socket: &Path,
    _session_hint: Option<&str>,
) -> Value {
    unimplemented!("agent-control-foundation 8.2: initialize, nergal/ctl, timeout, fallbacks")
}

pub fn run(_argv: Vec<String>) -> i32 {
    unimplemented!("agent-control-foundation 8.2: parse, connect, print, exit code")
}

#[cfg(test)]
#[path = "client_tests.rs"]
mod tests;
