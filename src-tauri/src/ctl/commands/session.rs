use serde_json::Value;

use crate::ctl::CtlError;
use crate::ctl::host::CtlHost;
use crate::db::SharedDb;
use crate::mcp::{CallerInfo, DaemonContext};

pub async fn list(_ctx: &DaemonContext, _args: &Value) -> Result<Value, CtlError> {
    unimplemented!("agent-control-foundation 6.5: sessions with is_live and is_open")
}

pub async fn create_worktree(
    _ctx: &DaemonContext,
    _caller: &CallerInfo,
    _args: &Value,
) -> Result<Value, CtlError> {
    unimplemented!("agent-control-foundation 6.5: limits, build, first prompt, activation")
}

pub async fn open(_ctx: &DaemonContext, _args: &Value) -> Result<Value, CtlError> {
    unimplemented!("agent-control-foundation 6.5: deferred entry first, else session.open")
}

pub async fn close(_ctx: &DaemonContext, _args: &Value) -> Result<Value, CtlError> {
    unimplemented!("agent-control-foundation 6.5: not_open without a tab, else session.close")
}

/// Body of the task spawned after an answered frontend call.
pub async fn replay_deferred(_host: &dyn CtlHost, _db: &SharedDb) {
    unimplemented!("agent-control-foundation 4.4: replay the deferred queue once per trigger")
}

#[cfg(test)]
#[path = "session_tests.rs"]
mod tests;
