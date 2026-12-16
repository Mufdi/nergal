use serde_json::{Value, json};

pub const REASONS: [&str; 18] = [
    "browser_access_disabled",
    "no_browser_tab",
    "tab_not_found",
    "browser_unavailable",
    "invalid_args",
    "stale_ref",
    "not_actionable",
    "origin_blocked",
    "busy",
    "page_unresponsive",
    "stopped",
    "dialog_open",
    "no_dialog",
    "wait_timeout",
    "no_file_chooser",
    "path_not_allowed",
    "script_error",
    "snapshot_failed",
];

const ACCESS_HINT: &str = "Ask the user to turn on \"Agent access\" in the browser toolbar, or request it yourself: call the `ctl` tool with {\"command\": \"browser.access-set\", \"args\": {\"enabled\": true}} and the user answers a dialog. From a shell the same request is `nergal ctl browser.access-set enabled=true`.";

#[derive(Debug, Clone, PartialEq)]
pub struct ToolError {
    pub reason: &'static str,
    pub message: String,
    pub hint: Option<String>,
}

impl ToolError {
    pub fn new(reason: &'static str, message: impl Into<String>) -> Self {
        Self {
            reason,
            message: message.into(),
            hint: None,
        }
    }

    pub fn with_hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    pub fn to_value(&self) -> Value {
        json!({
            "ok": false,
            "error": {
                "reason": self.reason,
                "message": self.message,
                "hint": self.hint,
            },
        })
    }

    pub fn browser_access_disabled() -> Self {
        Self::new(
            "browser_access_disabled",
            "the browser permission of this session is off",
        )
        .with_hint(ACCESS_HINT)
    }

    pub fn no_browser_tab(message: impl Into<String>) -> Self {
        Self::new("no_browser_tab", message)
    }

    pub fn tab_not_found(message: impl Into<String>) -> Self {
        Self::new("tab_not_found", message)
    }

    pub fn browser_unavailable(message: impl Into<String>) -> Self {
        Self::new("browser_unavailable", message)
    }

    pub fn invalid_args(message: impl Into<String>) -> Self {
        Self::new("invalid_args", message)
    }

    pub fn stale_ref(message: impl Into<String>) -> Self {
        Self::new("stale_ref", message)
    }

    pub fn not_actionable(message: impl Into<String>) -> Self {
        Self::new("not_actionable", message)
    }

    pub fn origin_blocked(message: impl Into<String>) -> Self {
        Self::new("origin_blocked", message)
    }

    pub fn busy(message: impl Into<String>) -> Self {
        Self::new("busy", message)
    }

    pub fn page_unresponsive(message: impl Into<String>) -> Self {
        Self::new("page_unresponsive", message)
    }

    pub fn stopped(message: impl Into<String>) -> Self {
        Self::new("stopped", message)
    }

    pub fn dialog_open(message: impl Into<String>) -> Self {
        Self::new("dialog_open", message)
    }

    pub fn no_dialog(message: impl Into<String>) -> Self {
        Self::new("no_dialog", message)
    }

    pub fn wait_timeout(message: impl Into<String>) -> Self {
        Self::new("wait_timeout", message)
    }

    pub fn no_file_chooser(message: impl Into<String>) -> Self {
        Self::new("no_file_chooser", message)
    }

    pub fn path_not_allowed(message: impl Into<String>) -> Self {
        Self::new("path_not_allowed", message)
    }

    pub fn script_error(message: impl Into<String>) -> Self {
        Self::new("script_error", message)
    }

    pub fn snapshot_failed(message: impl Into<String>) -> Self {
        Self::new("snapshot_failed", message)
    }
}
