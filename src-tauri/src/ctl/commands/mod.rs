pub mod agent_control;
pub mod blocking;
pub mod browser_access;
pub mod common;
pub mod git_files;
pub mod integrations;
pub mod layout;
pub mod refs;
pub mod resolve;
pub mod schemas;
pub mod session;
pub mod session_ops;
pub mod settable;
pub mod settings;
pub mod ui_actions;
pub mod workspace;
pub mod worktree;

use serde_json::Value;
use tauri::{AppHandle, Manager};

use crate::config::{Config, ConfigHandle};
use crate::ctl::CtlError;

fn absolute_path(command: &str, args: &Value, field: &str) -> Result<(), CtlError> {
    let Some(path) = args
        .get(field)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|path| !path.is_empty())
    else {
        return Ok(());
    };
    if std::path::Path::new(path).is_absolute() {
        return Ok(());
    }
    Err(CtlError::new(
        "path_not_absolute",
        format!("`{command}` needs an absolute `{field}`"),
    ))
}

/// Checks the schema cannot express, run before any dialog or window call.
pub fn check_args(command: &str, args: &Value) -> Result<(), CtlError> {
    layout::check_args(command, args)?;
    integrations::check_args(command, args)?;
    match command {
        "workspace.create" => absolute_path(command, args, "path"),
        "workspace.set-openspec-dir" | "workspace.set-plans-dir" => {
            absolute_path(command, args, "dir")
        }
        _ => git_files::check_args(command, args),
    }
}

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

#[cfg(test)]
pub(crate) mod git_files_support;

#[cfg(test)]
mod git_tests;

#[cfg(test)]
mod git_destructive_tests;

#[cfg(test)]
mod stash_tests;

#[cfg(test)]
mod branch_tests;

#[cfg(test)]
mod ship_tests;

#[cfg(all(test, unix))]
mod pr_gh_error_tests;

#[cfg(test)]
mod cleanup_tests;

#[cfg(test)]
mod conflict_tests;

#[cfg(test)]
mod plan_tests;

#[cfg(test)]
mod annotation_tests;

#[cfg(test)]
mod task_tests;

#[cfg(test)]
mod openspec_tests;

#[cfg(test)]
mod file_tests;

#[cfg(test)]
mod search_tests;

#[cfg(test)]
pub(crate) mod transcript_support;

#[cfg(test)]
mod search_transcripts_fragment_tests;

#[cfg(test)]
mod search_transcripts_allow_list_tests;

#[cfg(test)]
mod search_transcripts_mask_tests;

#[cfg(test)]
mod search_transcripts_detector_tests;

#[cfg(test)]
mod search_transcripts_scope_tests;

#[cfg(test)]
mod search_transcripts_review_tests;

#[cfg(test)]
mod search_transcripts_backtick_tests;

#[cfg(test)]
mod plan_content_tests;

#[cfg(test)]
#[path = "review_fix_security_tests.rs"]
mod review_fix_security_tests;

#[cfg(test)]
#[path = "review_fix_plan_tests.rs"]
mod review_fix_plan_tests;

#[cfg(test)]
#[path = "review_fix_notes_tests.rs"]
mod review_fix_notes_tests;

#[cfg(test)]
#[path = "review_fix_misc_tests.rs"]
mod review_fix_misc_tests;

#[cfg(test)]
#[path = "round2_fix_tests.rs"]
mod round2_fix_tests;

#[cfg(test)]
#[path = "round3_fix_tests.rs"]
mod round3_fix_tests;

#[cfg(test)]
#[path = "round4_fix_tests.rs"]
mod round4_fix_tests;

#[cfg(test)]
#[path = "round2_conformance_tests.rs"]
mod round2_conformance_tests;

#[cfg(test)]
mod browser_access_tests;

#[cfg(all(test, unix))]
mod notice_corner_tests;

#[cfg(test)]
#[path = "settings_complete_tests.rs"]
mod settings_complete_tests;

#[cfg(test)]
#[path = "settings_text_size_tests.rs"]
mod settings_text_size_tests;

#[cfg(test)]
#[path = "onboarding_tests.rs"]
mod onboarding_tests;
