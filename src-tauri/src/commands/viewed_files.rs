use std::path::{Component, Path, PathBuf};

use sha2::{Digest, Sha256};
use tauri::State;

use super::shared::{blocking, resolve_session_cwd};
use crate::db::SharedDb;

/// The viewed state of one file. It is viewed when both digests are equal, and
/// changed since viewed when they differ.
#[derive(Clone, Debug, serde::Serialize)]
pub struct ViewedState {
    /// The path as the caller spelled it.
    pub requested: String,
    /// The path that identifies the mark.
    pub path: String,
    /// Digest of the diff that the user viewed.
    pub marked: Option<String>,
    /// Digest of the diff now. None without a mark, or without a diff.
    pub current: Option<String>,
}

/// A file of a pull request with the diff text that the webview shows for it.
#[derive(Clone, Debug, serde::Deserialize)]
pub struct PrFileText {
    pub path: String,
    pub diff_text: String,
}

/// The digest that stands for a diff text in a mark, in lowercase hex.
pub(crate) fn diff_digest(diff_text: &str) -> String {
    Sha256::digest(diff_text.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// Mark a file of the session diff as viewed with the text on screen, or remove
/// its mark when there is no text.
#[tauri::command]
pub async fn set_file_viewed(
    db: State<'_, SharedDb>,
    session_id: String,
    file_path: String,
    diff_text: Option<String>,
) -> Result<ViewedState, String> {
    let db = db.inner().clone();
    blocking(move || set_file_viewed_core(&db, &session_id, &file_path, diff_text.as_deref())).await
}

pub(crate) fn set_file_viewed_core(
    db: &SharedDb,
    session_id: &str,
    file_path: &str,
    diff_text: Option<&str>,
) -> Result<ViewedState, String> {
    let cwd = {
        let db = db.lock().map_err(|e| e.to_string())?;
        resolve_session_cwd(&db, session_id)?
    };
    let path = mark_path(&cwd, file_path);
    let marked = diff_text.map(diff_digest);
    // Before the save: an error here must mean that nothing was saved.
    let current = match marked {
        Some(_) => current_digest(&cwd, &path)?,
        None => None,
    };
    db.lock()
        .map_err(|e| e.to_string())?
        .set_viewed_file(session_id, &path, marked.as_deref())
        .map_err(|e| e.to_string())?;
    Ok(ViewedState {
        requested: file_path.to_string(),
        path,
        marked,
        current,
    })
}

/// The viewed state of each path of a session. A path whose diff cannot be read
/// is left out.
#[tauri::command]
pub async fn get_viewed_files(
    db: State<'_, SharedDb>,
    session_id: String,
    paths: Vec<String>,
) -> Result<Vec<ViewedState>, String> {
    let db = db.inner().clone();
    blocking(move || get_viewed_files_core(&db, &session_id, &paths)).await
}

pub(crate) fn get_viewed_files_core(
    db: &SharedDb,
    session_id: &str,
    paths: &[String],
) -> Result<Vec<ViewedState>, String> {
    let (cwd, marks) = {
        let db = db.lock().map_err(|e| e.to_string())?;
        let cwd = resolve_session_cwd(&db, session_id)?;
        let marks = db.viewed_files(session_id).map_err(|e| e.to_string())?;
        (cwd, marks)
    };
    let mut states = Vec::with_capacity(paths.len());
    for requested in paths {
        let path = mark_path(&cwd, requested);
        let marked = marks.get(&path).cloned();
        let current = match marked {
            Some(_) => match current_digest(&cwd, &path) {
                Ok(current) => current,
                Err(error) => {
                    tracing::warn!(%error, %path, "could not read the diff of a viewed file");
                    continue;
                }
            },
            None => None,
        };
        states.push(ViewedState {
            requested: requested.clone(),
            path,
            marked,
            current,
        });
    }
    Ok(states)
}

/// Mark a file of a pull request as viewed with the text on screen, or remove
/// its mark when there is no text.
#[tauri::command]
pub async fn set_pr_file_viewed(
    db: State<'_, SharedDb>,
    workspace_id: String,
    pr_number: u32,
    path: String,
    diff_text: Option<String>,
) -> Result<ViewedState, String> {
    let db = db.inner().clone();
    blocking(move || {
        set_pr_file_viewed_core(&db, &workspace_id, pr_number, &path, diff_text.as_deref())
    })
    .await
}

pub(crate) fn set_pr_file_viewed_core(
    db: &SharedDb,
    workspace_id: &str,
    pr_number: u32,
    path: &str,
    diff_text: Option<&str>,
) -> Result<ViewedState, String> {
    let marked = diff_text.map(diff_digest);
    db.lock()
        .map_err(|e| e.to_string())?
        .set_viewed_pr_file(workspace_id, pr_number, path, marked.as_deref())
        .map_err(|e| e.to_string())?;
    Ok(ViewedState {
        requested: path.to_string(),
        path: path.to_string(),
        current: marked.clone(),
        marked,
    })
}

/// The viewed state of each file of a pull request, against the given texts.
#[tauri::command]
pub async fn get_viewed_pr_files(
    db: State<'_, SharedDb>,
    workspace_id: String,
    pr_number: u32,
    files: Vec<PrFileText>,
) -> Result<Vec<ViewedState>, String> {
    let db = db.inner().clone();
    blocking(move || get_viewed_pr_files_core(&db, &workspace_id, pr_number, &files)).await
}

pub(crate) fn get_viewed_pr_files_core(
    db: &SharedDb,
    workspace_id: &str,
    pr_number: u32,
    files: &[PrFileText],
) -> Result<Vec<ViewedState>, String> {
    let marks = db
        .lock()
        .map_err(|e| e.to_string())?
        .viewed_pr_files(workspace_id, pr_number)
        .map_err(|e| e.to_string())?;
    Ok(files
        .iter()
        .map(|file| {
            let marked = marks.get(&file.path).cloned();
            ViewedState {
                requested: file.path.clone(),
                path: file.path.clone(),
                current: marked.as_ref().map(|_| diff_digest(&file.diff_text)),
                marked,
            }
        })
        .collect())
}

fn current_digest(cwd: &Path, path: &str) -> Result<Option<String>, String> {
    let diff = crate::worktree::session_file_diff(cwd, path).map_err(|e| e.to_string())?;
    let has_diff = !diff.unchanged && !diff.text.is_empty();
    Ok(has_diff.then(|| diff_digest(&diff.text)))
}

/// One spelling per file: relative to the working directory, or absolute when
/// the file lies outside it.
fn mark_path(cwd: &Path, file_path: &str) -> String {
    let absolute = without_dots(&cwd.join(file_path));
    absolute
        .strip_prefix(without_dots(cwd))
        .unwrap_or(&absolute)
        .to_string_lossy()
        .into_owned()
}

// Not `canonicalize`: a deleted file has a mark too.
fn without_dots(path: &Path) -> PathBuf {
    let mut clean = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                clean.pop();
            }
            Component::Prefix(_) | Component::RootDir | Component::Normal(_) => {
                clean.push(component);
            }
        }
    }
    clean
}
