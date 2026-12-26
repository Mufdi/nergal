use tauri::State;

use crate::agents::state::AgentRuntimeState;
use crate::db::{Database, SharedDb};
use crate::models::Workspace;

async fn with_db<T: Send + 'static>(
    db: SharedDb,
    work: impl FnOnce(&Database) -> anyhow::Result<T> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let db = db.lock().map_err(|e| e.to_string())?;
        work(&db).map_err(|e| format!("{e:#}"))
    })
    .await
    .map_err(|e| e.to_string())?
}

pub(crate) fn restore(
    db: &SharedDb,
    agents: &AgentRuntimeState,
    workspace_id: &str,
) -> Result<Workspace, String> {
    let mut workspace = db
        .lock()
        .map_err(|e| e.to_string())?
        .restore_workspace(workspace_id)
        .map_err(|e| format!("{e:#}"))?;
    super::workspaces_sessions::fill_runtime_fields(agents, &mut workspace);
    Ok(workspace)
}

/// Only hides. The window closes the sessions once this has succeeded.
#[tauri::command]
pub(crate) async fn archive_workspace(
    db: State<'_, SharedDb>,
    workspace_id: String,
) -> Result<(), String> {
    with_db(db.inner().clone(), move |db| {
        db.set_workspace_archived(&workspace_id, true)
    })
    .await
}

#[tauri::command]
pub(crate) async fn restore_workspace(
    db: State<'_, SharedDb>,
    agents: State<'_, AgentRuntimeState>,
    workspace_id: String,
) -> Result<Workspace, String> {
    let db = db.inner().clone();
    let agents = agents.inner().clone();
    tauri::async_runtime::spawn_blocking(move || restore(&db, &agents, &workspace_id))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub(crate) async fn get_archived_workspaces(
    db: State<'_, SharedDb>,
) -> Result<Vec<Workspace>, String> {
    with_db(db.inner().clone(), |db| db.get_archived_workspaces()).await
}

#[cfg(test)]
#[path = "workspace_archive_tests.rs"]
mod tests;
