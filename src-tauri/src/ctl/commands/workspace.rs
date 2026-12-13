use serde_json::{Value, json};

use crate::ctl::CtlError;
use crate::mcp::DaemonContext;

pub fn list(ctx: &DaemonContext) -> Result<Value, CtlError> {
    let workspaces = ctx
        .with_db(|db| db.get_workspaces())
        .map_err(|e| CtlError::new("failed", format!("{e:#}")))?;
    let entries: Vec<Value> = workspaces
        .iter()
        .map(|workspace| {
            json!({
                "id": workspace.id,
                "name": workspace.name,
                "repo_path": workspace.repo_path,
                "is_git": crate::worktree::is_git_repo(&workspace.repo_path),
            })
        })
        .collect();
    Ok(Value::Array(entries))
}

#[cfg(test)]
#[path = "workspace_tests.rs"]
mod tests;
