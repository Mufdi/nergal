use serde_json::{Value, json};

use super::common::refuse_pending_session;
use crate::ctl::CtlError;
use crate::ctl::registry::find;
use crate::mcp::DaemonContext;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionClass {
    View,
    Session,
    Zone,
    Dialog,
    Editor,
    Excluded,
}

impl ActionClass {
    fn as_str(self) -> &'static str {
        match self {
            Self::View => "view",
            Self::Session => "session",
            Self::Zone => "zone",
            Self::Dialog => "dialog",
            Self::Editor => "editor",
            Self::Excluded => "excluded",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionRule {
    Always,
    Never,
    Depends(&'static str),
}

#[derive(Debug, Clone, Copy)]
pub struct ActionRow {
    pub id: &'static str,
    pub label: &'static str,
    pub class: ActionClass,
    pub rule: ActionRule,
    pub replaced_by: Option<&'static str>,
}

const FROZEN_ID: &str = "open-clickup";

pub const ACTIONS: &[ActionRow] = &[
    ActionRow {
        id: "leader",
        label: "Leader key",
        class: ActionClass::Excluded,
        rule: ActionRule::Never,
        replaced_by: None,
    },
    ActionRow {
        id: "toggle-sidebar",
        label: "Toggle Sidebar",
        class: ActionClass::View,
        rule: ActionRule::Never,
        replaced_by: None,
    },
    ActionRow {
        id: "toggle-sidebar-leader",
        label: "Toggle Sidebar",
        class: ActionClass::View,
        rule: ActionRule::Never,
        replaced_by: None,
    },
    ActionRow {
        id: "toggle-right-panel",
        label: "Toggle Right Panel",
        class: ActionClass::View,
        rule: ActionRule::Never,
        replaced_by: None,
    },
    ActionRow {
        id: "focus-left",
        label: "Focus Left",
        class: ActionClass::Excluded,
        rule: ActionRule::Never,
        replaced_by: None,
    },
    ActionRow {
        id: "focus-right",
        label: "Focus Right",
        class: ActionClass::Excluded,
        rule: ActionRule::Never,
        replaced_by: None,
    },
    ActionRow {
        id: "focus-terminal",
        label: "Focus Terminal",
        class: ActionClass::Excluded,
        rule: ActionRule::Never,
        replaced_by: None,
    },
    ActionRow {
        id: "focus-panel",
        label: "Focus Right Panel",
        class: ActionClass::Excluded,
        rule: ActionRule::Never,
        replaced_by: None,
    },
    ActionRow {
        id: "toggle-quake",
        label: "Toggle Quake Terminal",
        class: ActionClass::Excluded,
        rule: ActionRule::Never,
        replaced_by: Some("quake.set"),
    },
    ActionRow {
        id: "open-shell-pane",
        label: "Open Shell Pane",
        class: ActionClass::Excluded,
        rule: ActionRule::Never,
        replaced_by: Some("pane.open-shell"),
    },
    ActionRow {
        id: "toggle-ports",
        label: "Toggle Ports",
        class: ActionClass::View,
        rule: ActionRule::Never,
        replaced_by: None,
    },
    ActionRow {
        id: "toggle-notifications",
        label: "Toggle Notification History",
        class: ActionClass::View,
        rule: ActionRule::Never,
        replaced_by: None,
    },
    ActionRow {
        id: "toggle-reading-mode",
        label: "Toggle Reading Mode",
        class: ActionClass::Zone,
        rule: ActionRule::Never,
        replaced_by: None,
    },
    ActionRow {
        id: "toggle-markdown-preview",
        label: "Toggle Markdown Preview",
        class: ActionClass::View,
        rule: ActionRule::Never,
        replaced_by: None,
    },
    ActionRow {
        id: "nav-up",
        label: "Navigate Up",
        class: ActionClass::Excluded,
        rule: ActionRule::Never,
        replaced_by: None,
    },
    ActionRow {
        id: "nav-down",
        label: "Navigate Down",
        class: ActionClass::Excluded,
        rule: ActionRule::Never,
        replaced_by: None,
    },
    ActionRow {
        id: "session-1",
        label: "Switch to Session 1",
        class: ActionClass::Excluded,
        rule: ActionRule::Never,
        replaced_by: Some("session.open"),
    },
    ActionRow {
        id: "session-2",
        label: "Switch to Session 2",
        class: ActionClass::Excluded,
        rule: ActionRule::Never,
        replaced_by: Some("session.open"),
    },
    ActionRow {
        id: "session-3",
        label: "Switch to Session 3",
        class: ActionClass::Excluded,
        rule: ActionRule::Never,
        replaced_by: Some("session.open"),
    },
    ActionRow {
        id: "session-4",
        label: "Switch to Session 4",
        class: ActionClass::Excluded,
        rule: ActionRule::Never,
        replaced_by: Some("session.open"),
    },
    ActionRow {
        id: "session-5",
        label: "Switch to Session 5",
        class: ActionClass::Excluded,
        rule: ActionRule::Never,
        replaced_by: Some("session.open"),
    },
    ActionRow {
        id: "session-6",
        label: "Switch to Session 6",
        class: ActionClass::Excluded,
        rule: ActionRule::Never,
        replaced_by: Some("session.open"),
    },
    ActionRow {
        id: "session-7",
        label: "Switch to Session 7",
        class: ActionClass::Excluded,
        rule: ActionRule::Never,
        replaced_by: Some("session.open"),
    },
    ActionRow {
        id: "session-8",
        label: "Switch to Session 8",
        class: ActionClass::Excluded,
        rule: ActionRule::Never,
        replaced_by: Some("session.open"),
    },
    ActionRow {
        id: "session-9",
        label: "Switch to Session 9",
        class: ActionClass::Excluded,
        rule: ActionRule::Never,
        replaced_by: Some("session.open"),
    },
    ActionRow {
        id: "new-session",
        label: "New Session",
        class: ActionClass::Dialog,
        rule: ActionRule::Never,
        replaced_by: None,
    },
    ActionRow {
        id: "focus-worktree-gate",
        label: "Focus Worktree Request",
        class: ActionClass::Excluded,
        rule: ActionRule::Never,
        replaced_by: Some("worktree.list"),
    },
    ActionRow {
        id: "close-session",
        label: "Close Active Session",
        class: ActionClass::Session,
        rule: ActionRule::Always,
        replaced_by: None,
    },
    ActionRow {
        id: "focus-pane-left",
        label: "Focus Pane Left",
        class: ActionClass::Excluded,
        rule: ActionRule::Never,
        replaced_by: Some("pane.focus"),
    },
    ActionRow {
        id: "focus-pane-right",
        label: "Focus Pane Right",
        class: ActionClass::Excluded,
        rule: ActionRule::Never,
        replaced_by: Some("pane.focus"),
    },
    ActionRow {
        id: "open-tab-in-pane",
        label: "Open Next Tab in New Pane",
        class: ActionClass::Excluded,
        rule: ActionRule::Never,
        replaced_by: Some("pane.split"),
    },
    ActionRow {
        id: "close-pane",
        label: "Close Pane",
        class: ActionClass::Session,
        rule: ActionRule::Always,
        replaced_by: None,
    },
    ActionRow {
        id: "project-1",
        label: "Jump to Project 1",
        class: ActionClass::Excluded,
        rule: ActionRule::Never,
        replaced_by: None,
    },
    ActionRow {
        id: "project-2",
        label: "Jump to Project 2",
        class: ActionClass::Excluded,
        rule: ActionRule::Never,
        replaced_by: None,
    },
    ActionRow {
        id: "project-3",
        label: "Jump to Project 3",
        class: ActionClass::Excluded,
        rule: ActionRule::Never,
        replaced_by: None,
    },
    ActionRow {
        id: "project-4",
        label: "Jump to Project 4",
        class: ActionClass::Excluded,
        rule: ActionRule::Never,
        replaced_by: None,
    },
    ActionRow {
        id: "project-5",
        label: "Jump to Project 5",
        class: ActionClass::Excluded,
        rule: ActionRule::Never,
        replaced_by: None,
    },
    ActionRow {
        id: "project-6",
        label: "Jump to Project 6",
        class: ActionClass::Excluded,
        rule: ActionRule::Never,
        replaced_by: None,
    },
    ActionRow {
        id: "project-7",
        label: "Jump to Project 7",
        class: ActionClass::Excluded,
        rule: ActionRule::Never,
        replaced_by: None,
    },
    ActionRow {
        id: "project-8",
        label: "Jump to Project 8",
        class: ActionClass::Excluded,
        rule: ActionRule::Never,
        replaced_by: None,
    },
    ActionRow {
        id: "project-9",
        label: "Jump to Project 9",
        class: ActionClass::Excluded,
        rule: ActionRule::Never,
        replaced_by: None,
    },
    ActionRow {
        id: "add-workspace",
        label: "Add Workspace",
        class: ActionClass::Dialog,
        rule: ActionRule::Never,
        replaced_by: None,
    },
    ActionRow {
        id: "next-tab",
        label: "Next Tab",
        class: ActionClass::Zone,
        rule: ActionRule::Never,
        replaced_by: None,
    },
    ActionRow {
        id: "prev-tab",
        label: "Previous Tab",
        class: ActionClass::Zone,
        rule: ActionRule::Never,
        replaced_by: None,
    },
    ActionRow {
        id: "save-file",
        label: "Save File",
        class: ActionClass::Editor,
        rule: ActionRule::Always,
        replaced_by: None,
    },
    ActionRow {
        id: "close-tab",
        label: "Close Active Tab (panel tab or session, by focused zone)",
        class: ActionClass::Zone,
        rule: ActionRule::Depends("the focus zone is not the right panel"),
        replaced_by: None,
    },
    ActionRow {
        id: "reopen-tab",
        label: "Reopen Last Closed (session if pending, else panel tab)",
        class: ActionClass::Zone,
        rule: ActionRule::Never,
        replaced_by: None,
    },
    ActionRow {
        id: "open-plan",
        label: "Open Plan Panel",
        class: ActionClass::View,
        rule: ActionRule::Never,
        replaced_by: None,
    },
    ActionRow {
        id: "open-files",
        label: "Open Files Panel",
        class: ActionClass::View,
        rule: ActionRule::Never,
        replaced_by: None,
    },
    ActionRow {
        id: "terminal-find",
        label: "Find in Terminal",
        class: ActionClass::Excluded,
        rule: ActionRule::Never,
        replaced_by: Some("session.search-output"),
    },
    ActionRow {
        id: "open-diff",
        label: "Open Diff Panel",
        class: ActionClass::View,
        rule: ActionRule::Never,
        replaced_by: None,
    },
    ActionRow {
        id: "open-spec",
        label: "Open Spec Panel",
        class: ActionClass::View,
        rule: ActionRule::Never,
        replaced_by: None,
    },
    ActionRow {
        id: "open-git",
        label: "Open Git Panel",
        class: ActionClass::View,
        rule: ActionRule::Never,
        replaced_by: None,
    },
    ActionRow {
        id: "open-browser",
        label: "Open Browser Panel",
        class: ActionClass::View,
        rule: ActionRule::Never,
        replaced_by: None,
    },
    ActionRow {
        id: "open-obsidian-finder",
        label: "Open Obsidian Panel",
        class: ActionClass::View,
        rule: ActionRule::Never,
        replaced_by: None,
    },
    ActionRow {
        id: "open-clickup",
        label: "Open ClickUp Panel",
        class: ActionClass::Excluded,
        rule: ActionRule::Never,
        replaced_by: None,
    },
    ActionRow {
        id: "browser-focus-url",
        label: "Focus Browser URL Bar",
        class: ActionClass::Excluded,
        rule: ActionRule::Never,
        replaced_by: None,
    },
    ActionRow {
        id: "browser-agent-stop",
        label: "Stop Browser Agent",
        class: ActionClass::Excluded,
        rule: ActionRule::Never,
        replaced_by: None,
    },
    ActionRow {
        id: "toggle-file-picker",
        label: "Toggle File Picker",
        class: ActionClass::View,
        rule: ActionRule::Never,
        replaced_by: None,
    },
    ActionRow {
        id: "toggle-activity",
        label: "Toggle Activity Drawer",
        class: ActionClass::View,
        rule: ActionRule::Never,
        replaced_by: None,
    },
    ActionRow {
        id: "open-linear",
        label: "Open Linear Panel",
        class: ActionClass::View,
        rule: ActionRule::Never,
        replaced_by: None,
    },
    ActionRow {
        id: "open-crosssession",
        label: "Open Cross-session Panel",
        class: ActionClass::View,
        rule: ActionRule::Never,
        replaced_by: None,
    },
    ActionRow {
        id: "open-agent-activity",
        label: "Open Agent Activity",
        class: ActionClass::Excluded,
        rule: ActionRule::Never,
        replaced_by: None,
    },
    ActionRow {
        id: "open-artifacts",
        label: "Open Artifacts Panel",
        class: ActionClass::View,
        rule: ActionRule::Never,
        replaced_by: None,
    },
    ActionRow {
        id: "toggle-scratchpad",
        label: "Toggle Scratchpad",
        class: ActionClass::View,
        rule: ActionRule::Never,
        replaced_by: None,
    },
    ActionRow {
        id: "obsidian-quick-capture",
        label: "Quick Capture to Obsidian",
        class: ActionClass::Dialog,
        rule: ActionRule::Never,
        replaced_by: None,
    },
    ActionRow {
        id: "obsidian-vault-search",
        label: "Search the Vault",
        class: ActionClass::Dialog,
        rule: ActionRule::Never,
        replaced_by: None,
    },
    ActionRow {
        id: "toggle-annotations",
        label: "Toggle Annotations Drawer",
        class: ActionClass::View,
        rule: ActionRule::Never,
        replaced_by: None,
    },
    ActionRow {
        id: "revise-or-resolve",
        label: "Revise Plan / Resolve Conflict / Apply PR Annotations (contextual)",
        class: ActionClass::Zone,
        rule: ActionRule::Always,
        replaced_by: None,
    },
    ActionRow {
        id: "toggle-translation",
        label: "Translate Document",
        class: ActionClass::Excluded,
        rule: ActionRule::Never,
        replaced_by: None,
    },
    ActionRow {
        id: "toggle-annotation-mode",
        label: "Toggle Annotation Mode",
        class: ActionClass::View,
        rule: ActionRule::Never,
        replaced_by: None,
    },
    ActionRow {
        id: "expand-zen",
        label: "Expand active panel to Zen",
        class: ActionClass::View,
        rule: ActionRule::Never,
        replaced_by: None,
    },
    ActionRow {
        id: "fullscreen-terminal",
        label: "Fullscreen Terminal",
        class: ActionClass::View,
        rule: ActionRule::Never,
        replaced_by: None,
    },
    ActionRow {
        id: "open-ide",
        label: "Open in IDE",
        class: ActionClass::Session,
        rule: ActionRule::Never,
        replaced_by: None,
    },
    ActionRow {
        id: "ship-session",
        label: "Ship (commit + push + PR)",
        class: ActionClass::Session,
        rule: ActionRule::Always,
        replaced_by: None,
    },
    ActionRow {
        id: "rename-branch",
        label: "Rename Branch",
        class: ActionClass::Dialog,
        rule: ActionRule::Never,
        replaced_by: None,
    },
    ActionRow {
        id: "clear-completed-tasks",
        label: "Clear Completed Tasks",
        class: ActionClass::Session,
        rule: ActionRule::Always,
        replaced_by: None,
    },
    ActionRow {
        id: "complete-merge",
        label: "Complete Merge",
        class: ActionClass::Session,
        rule: ActionRule::Always,
        replaced_by: None,
    },
    ActionRow {
        id: "push-session",
        label: "Push Session",
        class: ActionClass::Session,
        rule: ActionRule::Always,
        replaced_by: None,
    },
    ActionRow {
        id: "command-palette",
        label: "Command Palette",
        class: ActionClass::Excluded,
        rule: ActionRule::Never,
        replaced_by: Some("palette.set"),
    },
    ActionRow {
        id: "open-settings",
        label: "Open Settings",
        class: ActionClass::View,
        rule: ActionRule::Never,
        replaced_by: None,
    },
    ActionRow {
        id: "open-getting-started",
        label: "Open Getting Started",
        class: ActionClass::View,
        rule: ActionRule::Never,
        replaced_by: None,
    },
    ActionRow {
        id: "provider-status-claude",
        label: "Provider status: Claude",
        class: ActionClass::View,
        rule: ActionRule::Never,
        replaced_by: None,
    },
    ActionRow {
        id: "provider-status-openai",
        label: "Provider status: OpenAI",
        class: ActionClass::View,
        rule: ActionRule::Never,
        replaced_by: None,
    },
    ActionRow {
        id: "text-size-increase",
        label: "Increase Text Size",
        class: ActionClass::Zone,
        rule: ActionRule::Never,
        replaced_by: None,
    },
    ActionRow {
        id: "text-size-decrease",
        label: "Decrease Text Size",
        class: ActionClass::Zone,
        rule: ActionRule::Never,
        replaced_by: None,
    },
    ActionRow {
        id: "text-size-reset",
        label: "Reset Text Size",
        class: ActionClass::Zone,
        rule: ActionRule::Never,
        replaced_by: None,
    },
];

fn row(id: &str) -> Option<&'static ActionRow> {
    ACTIONS.iter().find(|row| row.id == id)
}

/// Rebinding an action that `ui.action` can ask about moves it onto keys the user presses
/// by habit, so the rebind needs the same consent.
pub fn guarded_by_rule(id: &str) -> bool {
    row(id).is_some_and(|entry| entry.rule != ActionRule::Never)
}

pub fn is_destructive(args: &Value, _: &crate::config::AgentControlConfig) -> bool {
    let Some(entry) = args.get("id").and_then(Value::as_str).and_then(row) else {
        return false;
    };
    match entry.rule {
        ActionRule::Always => true,
        ActionRule::Never => false,
        ActionRule::Depends(_) => args.get("zone").and_then(Value::as_str) != Some("panel"),
    }
}

pub fn list() -> Value {
    let entries: Vec<Value> = ACTIONS
        .iter()
        .map(|entry| {
            let (destructive, when) = match entry.rule {
                ActionRule::Always => ("always", None),
                ActionRule::Never => ("never", None),
                ActionRule::Depends(when) => ("depends", Some(when)),
            };
            let reason = if entry.id == FROZEN_ID {
                Some("frozen: ClickUp is not supported")
            } else if entry.class == ActionClass::Excluded && entry.replaced_by.is_none() {
                Some("for the user only")
            } else {
                None
            };
            json!({
                "id": entry.id,
                "label": entry.label,
                "class": entry.class.as_str(),
                "destructive": destructive,
                "destructive_when": when,
                "replaced_by": entry.replaced_by,
                "reason": reason,
            })
        })
        .collect();
    Value::Array(entries)
}

pub async fn run(ctx: &DaemonContext, args: &Value) -> Result<Value, CtlError> {
    let id = args
        .get("id")
        .and_then(Value::as_str)
        .ok_or_else(|| CtlError::new("invalid_args", "`id` is required"))?;
    let entry = row(id).ok_or_else(|| {
        CtlError::new("unknown_action", format!("`{id}` is not a shortcut action"))
            .with_hint("run `ui.actions` to list the ids")
    })?;
    if id == FROZEN_ID {
        return Err(CtlError::new("frozen", "ClickUp is not supported yet"));
    }
    if entry.class == ActionClass::Excluded {
        let hint = match entry.replaced_by {
            Some(command) => format!("use `{command}` instead"),
            None => "this action is for the user only".to_string(),
        };
        return Err(CtlError::new(
            "not_agent_facing",
            format!("`{id}` is not available to agents"),
        )
        .with_hint(hint));
    }
    if let Some(session_id) = args.get("session_id").and_then(Value::as_str) {
        refuse_pending_session(ctx, session_id).await?;
    }
    let spec = find("ui.action")
        .ok_or_else(|| CtlError::new("internal", "`ui.action` is not registered"))?;
    ctx.ctl
        .host
        .frontend_call(
            spec.name,
            args.clone(),
            std::time::Duration::from_secs(spec.timeout_secs),
        )
        .await
}

#[cfg(test)]
#[path = "ui_actions_tests.rs"]
mod tests;
