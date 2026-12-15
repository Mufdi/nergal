use std::path::PathBuf;

use serde_json::Value;

use crate::ctl::CtlError;
use crate::mcp::{CallerInfo, DaemonContext};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedSession {
    pub id: String,
    pub cwd: PathBuf,
    pub workspace_id: String,
    pub worktree_branch: Option<String>,
}

pub fn resolve_session(
    _ctx: &DaemonContext,
    _caller: &CallerInfo,
    _args: &Value,
) -> Result<ResolvedSession, CtlError> {
    Err(CtlError::new(
        "not_implemented",
        "session resolution is not built yet",
    ))
}

#[cfg(test)]
#[path = "resolve_tests.rs"]
mod tests;
