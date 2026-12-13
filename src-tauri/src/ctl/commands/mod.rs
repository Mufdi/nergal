pub mod agent_control;
pub mod layout;
pub mod session;
pub mod settable;
pub mod settings;
pub mod ui_actions;
pub mod workspace;
pub mod worktree;

use serde_json::Value;
use tauri::{AppHandle, Manager};

use crate::config::{Config, ConfigHandle};

pub struct AppSideEffects {
    app: Option<AppHandle>,
}

impl AppSideEffects {
    pub fn new(app: AppHandle) -> Self {
        Self { app: Some(app) }
    }

    pub fn headless() -> Self {
        Self { app: None }
    }
}

fn expect_bool(value: &Value) -> Result<bool, String> {
    value
        .as_bool()
        .ok_or_else(|| "expected a boolean".to_string())
}

fn expect_str(value: &Value) -> Result<&str, String> {
    value
        .as_str()
        .ok_or_else(|| "expected a string".to_string())
}

impl settings::SideEffects for AppSideEffects {
    fn apply(&self, key: &str, handle: &ConfigHandle, value: &Value) -> Result<(), String> {
        match key {
            "mcp_server_enabled" => crate::mcp::mcp_set_enabled_with(handle, expect_bool(value)?),
            "cross_session.enabled" => {
                crate::mcp::messaging::cross_session_set_enabled_with(handle, expect_bool(value)?)
            }
            "agent_spawned_worktrees.enabled" => {
                crate::mcp::worktree_sessions::agent_worktrees_set_enabled_with(
                    handle,
                    expect_bool(value)?,
                )
            }
            "notification_level" => {
                let level = expect_str(value)?;
                Config::patch_raw_at(&handle.path, &*handle.notify, |raw| {
                    crate::commands::notification_level_patch(raw, level)
                })
            }
            "scratchpad_path" => {
                let app = self
                    .app
                    .clone()
                    .ok_or_else(|| "the app is not available".to_string())?;
                let state = app.state::<crate::scratchpad::commands::ScratchpadState>();
                crate::scratchpad::commands::scratchpad_set_path_with(
                    handle,
                    &state,
                    app.clone(),
                    expect_str(value)?.to_string(),
                )
                .map(|_| ())
            }
            other => Err(format!("`{other}` has no dedicated logic")),
        }
    }
}

#[cfg(test)]
#[path = "side_effects_routing_tests.rs"]
mod side_effects_routing_tests;
