use std::sync::Arc;

use serde_json::{Value, json};
use tauri::{Manager, State};

use crate::config::{AgentControlConfig, Config};
use crate::ctl::app_host::AppCtlHost;
use crate::ctl::bridge::{CtlBridge, check_respond_origin};
use crate::ctl::commands::session::replay_deferred;
use crate::db::{ActivityRow, SharedDb};

#[tauri::command]
pub fn ctl_respond(
    webview: tauri::Webview,
    bridge: State<'_, Arc<CtlBridge>>,
    id: String,
    reply: Value,
) -> Result<(), String> {
    check_respond_origin(webview.label())?;
    bridge.respond(&id, reply);
    Ok(())
}

#[tauri::command]
pub fn restart_ready(
    webview: tauri::Webview,
    ready: State<'_, crate::ctl::commands::integrations::restart::RestartReady>,
) -> Result<(), String> {
    check_respond_origin(webview.label())?;
    ready.signal();
    Ok(())
}

#[tauri::command]
pub async fn ctl_frontend_ready(
    webview: tauri::Webview,
    app: tauri::AppHandle,
    bridge: State<'_, Arc<CtlBridge>>,
    boot_id: String,
) -> Result<(), String> {
    check_respond_origin(webview.label())?;
    let queued = bridge.set_ready(boot_id);
    for entry in queued {
        bridge.defer_activation(entry);
    }
    let host = AppCtlHost::new(app.clone(), bridge.inner().clone());
    tauri::async_runtime::spawn(async move {
        let db = app.state::<SharedDb>();
        replay_deferred(&host, &db).await;
    });
    Ok(())
}

fn next_agent_control(
    current: AgentControlConfig,
    enabled: Option<bool>,
    free_mode: Option<bool>,
) -> Result<AgentControlConfig, String> {
    let next = current.after_set(enabled, free_mode);
    if free_mode == Some(true) && !next.enabled {
        return Err("free mode cannot be on while agent control is off".to_string());
    }
    Ok(next)
}

/// The UI is the one place that may turn either switch on without a dialog:
/// the user is the one clicking.
#[tauri::command]
pub fn agent_control_set(
    webview: tauri::Webview,
    enabled: Option<bool>,
    free_mode: Option<bool>,
) -> Result<AgentControlConfig, String> {
    set_agent_control(webview.label(), enabled, free_mode)
}

fn set_agent_control(
    label: &str,
    enabled: Option<bool>,
    free_mode: Option<bool>,
) -> Result<AgentControlConfig, String> {
    check_respond_origin(label)?;
    let before = Config::load().agent_control.enabled;
    let next = Config::update(|config| {
        let next = next_agent_control(config.agent_control, enabled, free_mode)?;
        config.agent_control = next;
        Ok(next)
    })?;
    if next.enabled != before {
        crate::agent_skill::sync_production(next.enabled);
    }
    Ok(next)
}

#[tauri::command]
pub fn agent_activity_list(
    db: State<'_, SharedDb>,
    limit: Option<usize>,
    before_id: Option<i64>,
) -> Result<Vec<ActivityRow>, String> {
    let guard = db
        .lock()
        .map_err(|e| format!("database lock poisoned: {e}"))?;
    guard
        .list_agent_activity_rows(limit.unwrap_or(50), before_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_config_snapshot() -> Value {
    let (rev, config) = Config::snapshot();
    json!({ "rev": rev, "config": config })
}

#[cfg(test)]
#[path = "ctl_api_tests.rs"]
mod tests;
