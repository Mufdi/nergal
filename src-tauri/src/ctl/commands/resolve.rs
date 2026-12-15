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
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
) -> Result<ResolvedSession, CtlError> {
    let id = args
        .get("session_id")
        .and_then(Value::as_str)
        .map(str::to_string)
        .or_else(|| caller.session.clone())
        .ok_or_else(|| {
            CtlError::new(
                "session_required",
                "pass `session_id`; this caller has no session",
            )
        })?;
    let found = ctx
        .with_db(|db| {
            let Some(session) = db.find_session(&id)? else {
                return Ok(None);
            };
            let cwd = crate::commands::shared::resolve_session_cwd(db, &id)
                .map_err(anyhow::Error::msg)?;
            Ok(Some((session, cwd)))
        })
        .map_err(|e| CtlError::new("failed", e.to_string()))?;
    let (session, cwd) =
        found.ok_or_else(|| CtlError::new("unknown_session", format!("no session `{id}`")))?;
    Ok(ResolvedSession {
        id,
        cwd,
        workspace_id: session.workspace_id,
        worktree_branch: session.worktree_branch,
    })
}

#[cfg(test)]
#[path = "resolve_tests.rs"]
mod tests;
