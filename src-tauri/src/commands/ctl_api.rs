use std::sync::Arc;

use serde_json::{Value, json};
use tauri::{Manager, State};

use crate::config::{AgentControlConfig, Config};
use crate::ctl::app_host::AppCtlHost;
use crate::ctl::bridge::{CtlBridge, check_respond_origin};
use crate::ctl::commands::session::replay_deferred;
use crate::db::{ActivityEntry, SharedDb};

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
pub async fn ctl_frontend_ready(
    app: tauri::AppHandle,
    bridge: State<'_, Arc<CtlBridge>>,
    boot_id: String,
) -> Result<(), String> {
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

/// The UI is the one place that may turn either switch on without a dialog:
/// the user is the one clicking.
#[tauri::command]
pub fn agent_control_set(
    enabled: Option<bool>,
    free_mode: Option<bool>,
) -> Result<AgentControlConfig, String> {
    Config::update(|config| {
        let next = AgentControlConfig {
            enabled: enabled.unwrap_or(config.agent_control.enabled),
            free_mode: free_mode.unwrap_or(config.agent_control.free_mode),
        };
        if next.free_mode && !next.enabled {
            return Err("free mode cannot be on while agent control is off".to_string());
        }
        config.agent_control = next;
        Ok(next)
    })
}

#[tauri::command]
pub fn agent_activity_list(
    db: State<'_, SharedDb>,
    limit: Option<usize>,
    before_id: Option<i64>,
) -> Result<Vec<ActivityEntry>, String> {
    let guard = db
        .lock()
        .map_err(|e| format!("database lock poisoned: {e}"))?;
    guard
        .list_agent_activity(limit.unwrap_or(50), before_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_config_snapshot() -> Value {
    let (rev, config) = Config::snapshot();
    json!({ "rev": rev, "config": config })
}
