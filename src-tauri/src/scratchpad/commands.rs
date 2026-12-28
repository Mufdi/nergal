//! Tauri command handlers for the scratchpad feature.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::Serialize;
use tauri::{AppHandle, State};

use super::watcher::ScratchpadWatcher;
use super::{
    ScratchTab, cleanup_orphan_tmps, create_note, default_scratchpad_dir, ensure_dir, list_notes,
    read_note_if_present, restore_from_trash, save_note, soft_delete,
};
use crate::commands::SaveOutcome;
use crate::db::SharedDb;

/// Tauri state owning the scratchpad runtime: current root path and the live
/// watcher (replaced on path change).
pub struct ScratchpadState {
    pub root: Mutex<PathBuf>,
    pub watcher: Mutex<Option<ScratchpadWatcher>>,
}

impl ScratchpadState {
    pub fn new(initial_root: PathBuf) -> Self {
        Self {
            root: Mutex::new(initial_root),
            watcher: Mutex::new(None),
        }
    }

    /// Resolve the current root path under the mutex.
    pub fn current_root(&self) -> PathBuf {
        self.root.lock().expect("scratchpad root mutex").clone()
    }

    /// Replace the active watcher with a new one bound to `new_root`.
    pub fn rewatch(&self, new_root: PathBuf, app: AppHandle) -> anyhow::Result<()> {
        {
            let mut guard = self.watcher.lock().expect("scratchpad watcher mutex");
            *guard = None;
        }
        let watcher = ScratchpadWatcher::spawn(new_root.clone(), app)?;
        *self.watcher.lock().expect("scratchpad watcher mutex") = Some(watcher);
        *self.root.lock().expect("scratchpad root mutex") = new_root;
        Ok(())
    }
}

#[derive(Debug, Serialize)]
pub struct ScratchpadGeometry {
    pub geometry_json: String,
    pub opacity: f64,
}

#[tauri::command]
pub fn scratchpad_get_path(state: State<'_, ScratchpadState>) -> Result<String, String> {
    Ok(state.current_root().display().to_string())
}

#[tauri::command]
pub fn scratchpad_default_path() -> String {
    default_scratchpad_dir().display().to_string()
}

#[tauri::command]
pub fn scratchpad_set_path(
    new_path: String,
    state: State<'_, ScratchpadState>,
    app: AppHandle,
) -> Result<String, String> {
    scratchpad_set_path_with(&crate::config::ConfigHandle::app(), &state, app, new_path)
}

pub fn scratchpad_set_path_with(
    handle: &crate::config::ConfigHandle,
    state: &ScratchpadState,
    app: AppHandle,
    new_path: String,
) -> Result<String, String> {
    let path = PathBuf::from(new_path);
    let canonical = ensure_dir(&path).map_err(|e| e.to_string())?;
    state
        .rewatch(canonical.clone(), app)
        .map_err(|e| e.to_string())?;
    if let Err(e) = handle.update(|config| {
        config.scratchpad_path = Some(canonical.clone());
        Ok(())
    }) {
        tracing::warn!("scratchpad_set_path: failed to persist to config: {e}");
    }
    Ok(canonical.display().to_string())
}

#[tauri::command]
pub fn scratchpad_list_tabs(state: State<'_, ScratchpadState>) -> Result<Vec<ScratchTab>, String> {
    let root = state.current_root();
    list_notes(&root).map_err(|e| e.to_string())
}

#[tauri::command]
pub(crate) async fn scratchpad_read_tab(
    tab_id: String,
    state: State<'_, ScratchpadState>,
) -> Result<Option<String>, String> {
    let root = state.current_root();
    tokio::task::spawn_blocking(move || read_tab_text(&root, &tab_id))
        .await
        .map_err(|e| e.to_string())?
}

fn read_tab_text(root: &Path, tab_id: &str) -> Result<Option<String>, String> {
    read_note_if_present(root, tab_id).map_err(|e| format!("{e:#}"))
}

#[tauri::command]
pub(crate) async fn scratchpad_write_tab(
    tab_id: String,
    content: String,
    expected: Option<String>,
    state: State<'_, ScratchpadState>,
) -> Result<SaveOutcome, String> {
    let root = state.current_root();
    tokio::task::spawn_blocking(move || {
        save_note(&root, &tab_id, &content, expected.as_deref()).map_err(|e| format!("{e:#}"))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn scratchpad_create_tab(state: State<'_, ScratchpadState>) -> Result<String, String> {
    let root = state.current_root();
    create_note(&root).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn scratchpad_close_tab(
    tab_id: String,
    state: State<'_, ScratchpadState>,
) -> Result<(), String> {
    let root = state.current_root();
    soft_delete(&root, &tab_id).map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub fn scratchpad_cleanup_tmps(state: State<'_, ScratchpadState>) -> Result<usize, String> {
    let root = state.current_root();
    cleanup_orphan_tmps(&root).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn scratchpad_restore_tab(
    tab_id: String,
    state: State<'_, ScratchpadState>,
) -> Result<bool, String> {
    let root = state.current_root();
    restore_from_trash(&root, &tab_id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn scratchpad_get_geometry(
    panel_id: String,
    db: State<'_, SharedDb>,
) -> Result<Option<ScratchpadGeometry>, String> {
    let guard = db.lock().map_err(|_| "db poisoned".to_string())?;
    let row = guard
        .get_panel_geometry(&panel_id)
        .map_err(|e| e.to_string())?;
    Ok(row.map(|(geometry_json, opacity)| ScratchpadGeometry {
        geometry_json,
        opacity,
    }))
}

#[tauri::command]
pub fn scratchpad_set_geometry(
    panel_id: String,
    geometry_json: String,
    opacity: f64,
    db: State<'_, SharedDb>,
) -> Result<(), String> {
    let guard = db.lock().map_err(|_| "db poisoned".to_string())?;
    guard
        .set_panel_geometry(&panel_id, &geometry_json, opacity)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn scratchpad_reveal_in_file_manager(
    app: tauri::AppHandle,
    state: State<'_, ScratchpadState>,
) -> Result<(), String> {
    let root = state.current_root();
    tokio::task::spawn_blocking(move || crate::platform_spawn::open_folder(&app, &root))
        .await
        .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_reason_of_a_failed_read() {
        let root =
            std::env::temp_dir().join(format!("nergal-scratch-read-{}", uuid::Uuid::new_v4()));
        let tab = create_note(&root).unwrap();
        std::fs::write(root.join(format!("scratch-{tab}.md")), [0xff, 0xfe]).unwrap();

        let error = read_tab_text(&root, &tab).expect_err("invalid UTF-8 was read");

        assert!(
            error.contains("stream did not contain valid UTF-8"),
            "{error}"
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_folder_that_cannot_be_read_is_not_a_missing_note() {
        let root =
            std::env::temp_dir().join(format!("nergal-scratch-file-{}", uuid::Uuid::new_v4()));
        std::fs::write(&root, "a file where the folder should be").unwrap();

        let read = read_tab_text(&root, "note");

        std::fs::remove_file(&root).unwrap();
        assert!(read.is_err(), "{read:?}");
    }
}
