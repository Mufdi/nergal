use super::host::{Activation, ActivationKind, CtlHost};
use super::spawn_guard::SpawnTicket;
use crate::config::ConfigHandle;
use crate::mcp::worktree_sessions::PendingWorktreeRequest;
use crate::models::Session;

pub async fn run_auto_approve(
    _host: &dyn CtlHost,
    _config: &ConfigHandle,
    _req: &PendingWorktreeRequest,
    _ticket: Option<SpawnTicket>,
) {
    unimplemented!("agent-control-foundation 5.8: re-check switches, approve, activate, record")
}

pub async fn activate_with_retry(
    _host: &dyn CtlHost,
    _session: &Session,
    _kind: ActivationKind,
) -> Activation {
    unimplemented!("agent-control-foundation 5.8: two attempts of 5 s, 1 s apart, then defer")
}

#[cfg(test)]
#[path = "auto_approve_tests.rs"]
mod tests;
