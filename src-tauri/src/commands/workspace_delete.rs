use std::path::{Path, PathBuf};

use tauri::State;

use crate::agents::state::AgentRuntimeState;
use crate::commands::workspaces_sessions::{
    AppCleanupEffects, CleanupEffects, CleanupNotice, deleted_branches_record,
    notices_after_removal, rows_to_delete_on_partial,
};
use crate::db::{Database, SharedDb};
use crate::obsidian::config::ResolvedObsidianConfig;
use crate::obsidian::moc::{BacklinkUpdater, MocBuilder, MocInputs};
use crate::worktree::loss::{WorktreeRisk, worktree_risks};
use crate::worktree::{DropPolicy, branch_checked_out_outside, droppable_tip};

#[derive(Debug, serde::Serialize)]
pub(crate) struct DeleteError {
    pub message: String,
    pub notices: Vec<CleanupNotice>,
}

impl From<String> for DeleteError {
    fn from(message: String) -> Self {
        Self {
            message,
            notices: Vec::new(),
        }
    }
}

struct Target {
    id: String,
    name: String,
    worktree: Option<PathBuf>,
    branch: Option<String>,
    merge_target: Option<String>,
    moc: Option<MocInputs>,
}

pub(crate) struct Gathered {
    workspace_id: String,
    repo_path: PathBuf,
    obsidian: Option<ResolvedObsidianConfig>,
    sessions: Vec<Target>,
}

pub(crate) struct Removed {
    workspace_id: String,
    seen: Vec<String>,
    /// (session id, has a worktree, kept)
    outcomes: Vec<(String, bool, bool)>,
    /// (session name, why it was kept)
    kept: Vec<(String, String)>,
    notices: Vec<CleanupNotice>,
}

/// `obsidian_overrides` is a parameter so tests never read the machine's override file and write
/// notes into a real vault.
pub(crate) fn gather(
    db: &SharedDb,
    workspace_id: &str,
    obsidian_overrides: &Path,
) -> Result<Gathered, DeleteError> {
    let db = db.lock().map_err(|e| e.to_string())?;
    // An unlisted workspace gathers nothing and still loses its rows, orphaning its worktrees.
    if db
        .workspace_archived(workspace_id)
        .map_err(|e| e.to_string())?
    {
        return Err("Restore the workspace before you delete it."
            .to_string()
            .into());
    }
    let workspace = db
        .get_workspaces()
        .map_err(|e| e.to_string())?
        .into_iter()
        .find(|w| w.id == workspace_id);
    let mut gathered = Gathered {
        workspace_id: workspace_id.to_string(),
        repo_path: PathBuf::new(),
        obsidian: None,
        sessions: Vec::new(),
    };
    let Some(workspace) = workspace else {
        return Ok(gathered);
    };
    gathered.repo_path = workspace.repo_path;
    gathered.obsidian = crate::obsidian::config::resolve_with(
        workspace_id,
        |w| db.get_obsidian_config(w),
        obsidian_overrides,
    )
    .ok();
    // The notes are gathered here because the rows and worktrees are gone later.
    gathered.sessions = workspace
        .sessions
        .into_iter()
        .map(|session| Target {
            moc: gathered
                .obsidian
                .as_ref()
                .and_then(|cfg| MocBuilder::gather(&session.id, cfg, &db).ok().flatten()),
            id: session.id,
            name: session.name,
            worktree: session.worktree_path,
            branch: session.worktree_branch,
            merge_target: session.merge_target,
        })
        .collect();
    Ok(gathered)
}

fn risk_reason(risk: WorktreeRisk) -> &'static str {
    match risk {
        WorktreeRisk::Uncommitted => "uncommitted changes",
        WorktreeRisk::DetachedCommits => "commits on no branch",
        WorktreeRisk::Submodule => "work in a submodule",
        WorktreeRisk::Unreadable => "could not check its worktree",
    }
}

pub(crate) fn remove(gathered: Gathered, accepted: &[String], record: &Path) -> Removed {
    if let Some(cfg) = &gathered.obsidian {
        for inputs in gathered.sessions.iter().filter_map(|s| s.moc.as_ref()) {
            if let Ok(Some(moc_path)) = inputs.render_and_write(cfg) {
                let _ = BacklinkUpdater::propagate(&moc_path, cfg);
            }
        }
    }

    let reclaimer = crate::worktree::DockerReclaimer::new();
    let mut removed = Removed {
        workspace_id: gathered.workspace_id,
        seen: Vec::new(),
        outcomes: Vec::new(),
        kept: Vec::new(),
        notices: Vec::new(),
    };
    let mut removals = Vec::new();
    let mut kept: Vec<Option<String>> = vec![None; gathered.sessions.len()];
    for (index, session) in gathered.sessions.iter().enumerate() {
        removed.seen.push(session.id.clone());
        let Some(worktree) = &session.worktree else {
            continue;
        };
        // Checked right before the removal: work can appear after the user confirmed.
        if !accepted.contains(&session.id) {
            let reasons: Vec<&str> = worktree_risks(worktree, &gathered.repo_path)
                .into_iter()
                .map(risk_reason)
                .collect();
            if !reasons.is_empty() {
                kept[index] = Some(reasons.join(", "));
                continue;
            }
        }
        let mut removal =
            crate::worktree::remove_worktree_reclaiming(&gathered.repo_path, worktree, &reclaimer);
        if removal.is_err() && matches!(worktree.try_exists(), Ok(false)) {
            removal = Ok(());
        }
        removals.push((index, session, removal));
    }

    // After all removals: a branch still checked out in another session's worktree reads as in use.
    for (index, session, removal) in removals {
        if let Err(e) = &removal {
            tracing::warn!(session_id = %session.id, error = %e, "worktree cleanup failed");
        }
        // Errs only for a failed reclaim, which keeps the session.
        match notices_after_removal(
            removal,
            &gathered.repo_path,
            session.branch.as_deref(),
            session.merge_target.as_deref(),
            record,
        ) {
            Ok(notices) => removed.notices.extend(notices),
            Err(e) => kept[index] = Some(e),
        }
    }
    for (session, reason) in gathered.sessions.iter().zip(kept) {
        removed.outcomes.push((
            session.id.clone(),
            session.worktree.is_some(),
            reason.is_some(),
        ));
        if let Some(reason) = reason {
            removed.kept.push((session.name.clone(), reason));
        }
    }
    removed
}

pub(crate) fn finish(
    db: &SharedDb,
    agents: &AgentRuntimeState,
    effects: &dyn CleanupEffects,
    mut removed: Removed,
) -> Result<Vec<CleanupNotice>, DeleteError> {
    let notices = std::mem::take(&mut removed.notices);
    let result = db
        .lock()
        .map_err(|e| e.to_string())
        .and_then(|db| delete_rows(&db, agents, effects, removed));
    match result {
        Ok(()) => Ok(notices),
        Err(message) => Err(DeleteError { message, notices }),
    }
}

fn delete_rows(
    db: &Database,
    agents: &AgentRuntimeState,
    effects: &dyn CleanupEffects,
    mut removed: Removed,
) -> Result<(), String> {
    let workspaces = db.get_all_workspaces().map_err(|e| e.to_string())?;
    let current = workspaces.iter().find(|w| w.id == removed.workspace_id);
    for session in current.iter().flat_map(|w| &w.sessions) {
        if !removed.seen.contains(&session.id) {
            removed.kept.push((
                session.name.clone(),
                "created during the deletion".to_string(),
            ));
        }
    }

    let mut live_changed = false;
    let mut thread_ids = Vec::new();
    let mut result = Ok(());
    if removed.kept.is_empty() {
        let deletion = db
            .delete_workspace(&removed.workspace_id)
            .map_err(|e| e.to_string())?;
        for id in &deletion.session_ids {
            live_changed |= agents.forget_session(id);
        }
        thread_ids = deletion.thread_ids;
    } else {
        for id in rows_to_delete_on_partial(&removed.outcomes) {
            match db.delete_session(&id) {
                Ok(ids) => {
                    live_changed |= agents.forget_session(&id);
                    thread_ids.extend(ids);
                }
                Err(e) => {
                    result = Err(e.to_string());
                    break;
                }
            }
        }
    }
    if live_changed {
        effects.session_forgotten();
    }
    effects.threads_deleted(&thread_ids);
    result?;
    if removed.kept.is_empty() {
        return Ok(());
    }
    let details: Vec<String> = removed
        .kept
        .iter()
        .map(|(name, reason)| format!("{name}: {reason}"))
        .collect();
    let count = removed.kept.len();
    let noun = if count == 1 { "session" } else { "sessions" };
    Err(format!(
        "Workspace kept: {count} {noun} could not be cleaned up. {}",
        details.join(" | ")
    ))
}

#[tauri::command]
pub(crate) async fn delete_workspace(
    app: tauri::AppHandle,
    db: State<'_, SharedDb>,
    agents: State<'_, AgentRuntimeState>,
    workspace_id: String,
    accepted_loss_session_ids: Vec<String>,
) -> Result<Vec<CleanupNotice>, DeleteError> {
    let db = db.inner().clone();
    let agents = agents.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let overrides = crate::obsidian::config::global_toml_path().unwrap_or_default();
        let gathered = gather(&db, &workspace_id, &overrides)?;
        let removed = remove(
            gathered,
            &accepted_loss_session_ids,
            &deleted_branches_record(),
        );
        finish(&db, &agents, &AppCleanupEffects(app), removed)
    })
    .await
    .map_err(|e| DeleteError::from(e.to_string()))?
}

#[derive(Debug, Default, serde::Serialize)]
pub(crate) struct DeletePreview {
    pub at_risk: Vec<AtRisk>,
    pub branches: Vec<String>,
}

#[derive(Debug, PartialEq, Eq, serde::Serialize)]
pub(crate) struct AtRisk {
    pub session_id: String,
    pub session_name: String,
    pub folder: String,
    pub reason: &'static str,
}

fn risk_code(risk: WorktreeRisk) -> &'static str {
    match risk {
        WorktreeRisk::Uncommitted => "uncommitted",
        WorktreeRisk::DetachedCommits => "detached_commits",
        WorktreeRisk::Submodule => "submodule",
        WorktreeRisk::Unreadable => "unreadable",
    }
}

/// What deleting the workspace would lose. Changes nothing.
pub(crate) fn preview(db: &SharedDb, workspace_id: &str) -> Result<DeletePreview, String> {
    let workspace = db
        .lock()
        .map_err(|e| e.to_string())?
        .get_workspaces()
        .map_err(|e| e.to_string())?
        .into_iter()
        .find(|w| w.id == workspace_id)
        .ok_or("workspace not found")?;
    let going: Vec<PathBuf> = workspace
        .sessions
        .iter()
        .filter_map(|s| s.worktree_path.clone())
        .collect();
    let mut preview = DeletePreview::default();
    for session in workspace.sessions {
        let Some(worktree) = session.worktree_path else {
            continue;
        };
        let folder = worktree
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        for risk in worktree_risks(&worktree, &workspace.repo_path) {
            preview.at_risk.push(AtRisk {
                session_id: session.id.clone(),
                session_name: session.name.clone(),
                folder: folder.clone(),
                reason: risk_code(risk),
            });
        }
        let Some(branch) = session.worktree_branch else {
            continue;
        };
        let policy = DropPolicy::RequireSafe {
            target: session.merge_target.as_deref(),
        };
        let in_use = || branch_checked_out_outside(&workspace.repo_path, &branch, &going);
        if droppable_tip(&workspace.repo_path, &branch, None, &policy, in_use).is_ok()
            && !preview.branches.contains(&branch)
        {
            preview.branches.push(branch);
        }
    }
    Ok(preview)
}

#[tauri::command]
pub(crate) async fn workspace_delete_preview(
    db: State<'_, SharedDb>,
    workspace_id: String,
) -> Result<DeletePreview, String> {
    let db = db.inner().clone();
    tauri::async_runtime::spawn_blocking(move || preview(&db, &workspace_id))
        .await
        .map_err(|e| e.to_string())?
}

#[cfg(test)]
#[path = "workspace_delete_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "workspace_delete_preview_tests.rs"]
mod preview_tests;

#[cfg(test)]
#[path = "workspace_delete_review_tests.rs"]
mod round1_tests;

#[cfg(test)]
#[path = "workspace_delete_archive_tests.rs"]
mod archive_tests;

#[cfg(test)]
#[path = "workspace_delete_notes_tests.rs"]
mod notes_tests;
