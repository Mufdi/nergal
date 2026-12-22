use std::sync::Arc;

use serde_json::Value;
use tauri::State;

use super::app_host::AppBrowserAgentHost;
use super::commands;
use super::tabs::{Mirror, MirrorTab};

type Host<'a> = State<'a, Arc<AppBrowserAgentHost>>;

#[tauri::command]
pub fn browser_agent_access_set(host: Host<'_>, session_id: String, enabled: bool) {
    commands::access_set(&**host, &session_id, enabled);
}

#[tauri::command]
pub fn browser_agent_access_get(host: Host<'_>, session_id: String) -> Value {
    commands::access_get(&**host, &session_id)
}

#[tauri::command]
pub fn browser_agent_stop(host: Host<'_>, session_id: String) {
    commands::stop(&**host, &session_id);
}

#[tauri::command]
pub fn browser_agent_session_closed(host: Host<'_>, session_id: String) {
    commands::session_closed(&**host, &session_id);
}

#[tauri::command]
pub fn browser_agent_view_set(
    host: Host<'_>,
    session_id: String,
    active_tab_id: Option<String>,
    tabs: Vec<MirrorTab>,
) {
    commands::view_set(
        &**host,
        &session_id,
        Mirror {
            active_tab_id,
            tabs,
        },
    );
}

#[tauri::command]
pub fn browser_agent_tab_opened(
    host: Host<'_>,
    session_id: String,
    from_tab: String,
    tab_id: String,
    url: String,
) {
    commands::tab_opened(&**host, &session_id, &from_tab, &tab_id, &url);
}
