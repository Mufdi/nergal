use tauri::State;

use super::shared::blocking;

use super::shared::resolve_session_cwd;
use crate::db::SharedDb;
use crate::hooks::state::HookState;

#[tauri::command]
pub async fn get_conflicted_files(
    db: State<'_, SharedDb>,
    session_id: String,
) -> Result<Vec<String>, String> {
    let db = db.inner().clone();
    blocking(move || get_conflicted_files_blocking(&db, session_id)).await
}

pub(crate) fn get_conflicted_files_blocking(
    db: &SharedDb,
    session_id: String,
) -> Result<Vec<String>, String> {
    let cwd = {
        let db = db.lock().map_err(|e| e.to_string())?;
        resolve_session_cwd(&db, &session_id)?
    };
    crate::worktree::conflicted_files(&cwd).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_file_conflict_versions(
    db: State<'_, SharedDb>,
    session_id: String,
    path: String,
) -> Result<crate::worktree::ConflictVersions, String> {
    conflict_versions_core(db.inner(), &session_id, &path)
}

pub(crate) fn conflict_versions_core(
    db: &SharedDb,
    session_id: &str,
    path: &str,
) -> Result<crate::worktree::ConflictVersions, String> {
    let cwd = {
        let db = db.lock().map_err(|e| e.to_string())?;
        resolve_session_cwd(&db, session_id)?
    };
    crate::worktree::file_conflict_versions(&cwd, path).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn save_conflict_resolution(
    db: State<'_, SharedDb>,
    session_id: String,
    path: String,
    merged: String,
) -> Result<Vec<String>, String> {
    conflict_resolve_core(db.inner(), &session_id, &path, &merged)
}

/// Stages the path the guard resolved, not the raw argument, so `./a.txt` and an absolute
/// path inside the worktree reach the same index entry.
pub(crate) fn conflict_resolve_core(
    db: &SharedDb,
    session_id: &str,
    path: &str,
    merged: &str,
) -> Result<Vec<String>, String> {
    conflict_resolve_with(db, session_id, path, merged, false)
}

/// `no_follow` is the ctl form: it refuses to write through a symlink planted after the path
/// was vetted. The webview command passes false and keeps its plain write.
pub(crate) fn conflict_resolve_with(
    db: &SharedDb,
    session_id: &str,
    path: &str,
    merged: &str,
    no_follow: bool,
) -> Result<Vec<String>, String> {
    let cwd = {
        let db = db.lock().map_err(|e| e.to_string())?;
        resolve_session_cwd(&db, session_id)?
    };
    let abs = if no_follow {
        crate::fs_guard::resolve_within_base_strict(&cwd, path)?
    } else {
        crate::fs_guard::resolve_within_base(&cwd, path)?
    };
    crate::fs_guard::write_file(&abs, merged.as_bytes(), no_follow)
        .map_err(|e| format!("failed to write: {e}"))?;
    let canonical_cwd = cwd.canonicalize().unwrap_or_else(|_| cwd.clone());
    let relative = abs
        .strip_prefix(&canonical_cwd)
        .or_else(|_| abs.strip_prefix(&cwd))
        .map_or_else(
            |_| path.to_string(),
            |rel| rel.to_string_lossy().into_owned(),
        );
    crate::worktree::stage_file(&cwd, &relative).map_err(|e| e.to_string())?;
    crate::worktree::conflicted_files(&cwd).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn build_conflict_prompt(
    db: State<'_, SharedDb>,
    session_id: String,
    path: String,
    ours: String,
    theirs: String,
    original_merged: String,
    intent: Option<String>,
) -> Result<String, String> {
    build_conflict_prompt_core(
        db.inner(),
        &session_id,
        &path,
        &ours,
        &theirs,
        &original_merged,
        intent.as_deref(),
    )
}

pub(crate) fn build_conflict_prompt_core(
    db: &SharedDb,
    session_id: &str,
    path: &str,
    ours: &str,
    theirs: &str,
    original_merged: &str,
    intent: Option<&str>,
) -> Result<String, String> {
    let cwd = {
        let db = db.lock().map_err(|e| e.to_string())?;
        resolve_session_cwd(&db, session_id)?
    };
    let branch = crate::worktree::current_branch(&cwd).unwrap_or_else(|_| "HEAD".into());

    let status_out = crate::worktree::git()
        .args(["status", "--short"])
        .current_dir(&cwd)
        .output();
    let status = status_out
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();

    let intent_section = intent
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(|s| format!("\n\nMy intent for this resolution:\n{s}\n"))
        .unwrap_or_default();

    let prompt = format!(
        "Resolve the merge conflict in `{path}` (worktree: `{cwd}`, branch: `{branch}`).\n\n\
         We ran `git merge --no-ff --no-commit <target>` which left MERGE_HEAD pending.\n\n\
         `git status --short`:\n```\n{status}```\n\n\
         --- ours (HEAD version) ---\n```\n{ours}\n```\n\n\
         --- theirs (incoming version) ---\n```\n{theirs}\n```\n\n\
         --- original working copy with conflict markers ---\n```\n{original_merged}\n```\
         {intent_section}\n\n\
         Steps:\n\
         1. Decide on the correct resolution, honoring my intent if stated.\n\
         2. Write the resolved contents back to `{path}` via the Edit tool.\n\
         3. Stage it with `git add {path}`.\n\
         4. If no other conflicts remain, finish the merge with `git commit --no-edit`.\n",
        cwd = cwd.display(),
    );
    Ok(prompt)
}

#[tauri::command]
pub fn enqueue_conflict_context(
    db: State<'_, SharedDb>,
    session_id: String,
    path: String,
    ours: String,
    theirs: String,
    merged: String,
    instruction: String,
) -> Result<String, String> {
    let cwd = {
        let db = db.lock().map_err(|e| e.to_string())?;
        resolve_session_cwd(&db, &session_id)?
    };
    let branch = crate::worktree::current_branch(&cwd).unwrap_or_else(|_| "HEAD".into());

    let status_out = crate::worktree::git()
        .args(["status", "--short"])
        .current_dir(&cwd)
        .output();
    let status = status_out
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();

    let feedback = format!(
        "You are resolving a merge conflict in `{path}` inside the worktree at `{cwd}`.\n\
         Current branch: `{branch}`. We ran `git merge --no-ff --no-commit <target>` which left MERGE_HEAD pending.\n\
         {instruction}\n\n\
         `git status --short`:\n```\n{status}```\n\n\
         --- ours (HEAD version) ---\n```\n{ours}\n```\n\n\
         --- theirs (incoming version) ---\n```\n{theirs}\n```\n\n\
         --- current working copy with conflict markers ---\n```\n{merged}\n```\n\n\
         Next steps:\n\
         1. Decide on the correct resolution.\n\
         2. Write the resolved contents back to `{path}` via the Edit tool.\n\
         3. Stage it with `git add {path}`.\n\
         4. If no other conflicts remain, finish the merge with `git commit --no-edit`.\n",
        cwd = cwd.display(),
    );
    HookState::set_pending_annotations(feedback).map_err(|e| e.to_string())?;

    // Return a short seed prompt the frontend will write to the terminal.
    Ok(format!("Resolve the merge conflict in {path}"))
}

#[cfg(test)]
#[path = "conflicts_core_tests.rs"]
mod conflicts_core_tests;
