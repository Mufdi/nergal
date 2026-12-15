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
        json!({})
    }

    pub fn browser_access_disabled() -> Self {
        Self::new("", "")
    }

    pub fn no_browser_tab(_message: impl Into<String>) -> Self {
        Self::new("", "")
    }

    pub fn tab_not_found(_message: impl Into<String>) -> Self {
        Self::new("", "")
    }

    pub fn browser_unavailable(_message: impl Into<String>) -> Self {
        Self::new("", "")
    }

    pub fn invalid_args(_message: impl Into<String>) -> Self {
        Self::new("", "")
    }

    pub fn stale_ref(_message: impl Into<String>) -> Self {
        Self::new("", "")
    }

    pub fn not_actionable(_message: impl Into<String>) -> Self {
        Self::new("", "")
    }

    pub fn origin_blocked(_message: impl Into<String>) -> Self {
        Self::new("", "")
    }

    pub fn busy(_message: impl Into<String>) -> Self {
        Self::new("", "")
    }

    pub fn page_unresponsive(_message: impl Into<String>) -> Self {
        Self::new("", "")
    }

    pub fn stopped(_message: impl Into<String>) -> Self {
        Self::new("", "")
    }

    pub fn dialog_open(_message: impl Into<String>) -> Self {
        Self::new("", "")
    }

    pub fn no_dialog(_message: impl Into<String>) -> Self {
        Self::new("", "")
    }

    pub fn wait_timeout(_message: impl Into<String>) -> Self {
        Self::new("", "")
    }

    pub fn no_file_chooser(_message: impl Into<String>) -> Self {
        Self::new("", "")
    }

    pub fn path_not_allowed(_message: impl Into<String>) -> Self {
        Self::new("", "")
    }

    pub fn script_error(_message: impl Into<String>) -> Self {
        Self::new("", "")
    }

    pub fn snapshot_failed(_message: impl Into<String>) -> Self {
        Self::new("", "")
    }
}
