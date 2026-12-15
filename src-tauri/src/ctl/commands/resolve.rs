use std::path::PathBuf;

use serde_json::Value;

use crate::ctl::CtlError;
use crate::db::SharedDb;
use crate::mcp::{CallerInfo, DaemonContext};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedSession {
    pub id: String,
    pub cwd: PathBuf,
    pub workspace_id: String,
    pub worktree_branch: Option<String>,
}

pub fn session_id_of(caller: &CallerInfo, args: &Value) -> Result<String, CtlError> {
    args.get("session_id")
        .and_then(Value::as_str)
        .map(str::to_string)
        .or_else(|| caller.session.clone())
        .ok_or_else(|| {
            CtlError::new(
                "session_required",
                "pass `session_id`; this caller has no session",
            )
        })
}

pub fn resolve_session_in(db: &SharedDb, id: String) -> Result<ResolvedSession, CtlError> {
    let found = {
        let guard = db
            .lock()
            .map_err(|_| CtlError::new("failed", "db lock poisoned"))?;
        let Some(session) = guard
            .find_session(&id)
            .map_err(|e| CtlError::new("failed", e.to_string()))?
        else {
            return Err(CtlError::new(
                "unknown_session",
                format!("no session `{id}`"),
            ));
        };
        let cwd = crate::commands::shared::resolve_session_cwd(&guard, &id)
            .map_err(|e| CtlError::new("failed", e))?;
        (session, cwd)
    };
    let (session, cwd) = found;
    Ok(ResolvedSession {
        id,
        cwd,
        workspace_id: session.workspace_id,
        worktree_branch: session.worktree_branch,
    })
}

pub fn resolve_session(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
) -> Result<ResolvedSession, CtlError> {
    resolve_session_in(&ctx.db, session_id_of(caller, args)?)
}

#[cfg(test)]
#[path = "resolve_tests.rs"]
mod tests;
