use tauri::State;

use crate::db::{SessionLayout, SharedDb};

#[tauri::command]
pub fn get_session_layout(db: State<'_, SharedDb>) -> Result<Option<SessionLayout>, String> {
    let db = db.lock().map_err(|e| e.to_string())?;
    db.get_session_layout().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn save_session_layout(layout: SessionLayout, db: State<'_, SharedDb>) -> Result<(), String> {
    let db = db.lock().map_err(|e| e.to_string())?;
    db.set_session_layout(&layout).map_err(|e| e.to_string())
}
