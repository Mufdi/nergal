use std::time::{Duration, Instant};

use serde_json::Value;

use super::error::ToolError;
use super::host::BrowserAgentHost;

pub const DIALOG_TTL: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DialogKind {
    Alert,
    Confirm,
    Prompt,
    BeforeUnload,
}

impl DialogKind {
    pub fn as_str(self) -> &'static str {
        ""
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DialogInfo {
    pub id: u64,
    pub kind: DialogKind,
    pub message: String,
    pub default_text: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DialogAnswer {
    Accept { text: Option<String> },
    Dismiss,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DialogDecision {
    Handled,
    Native,
}

#[derive(Default)]
pub struct DialogSlot;

impl DialogSlot {
    pub fn new() -> Self {
        Self
    }

    pub fn hold(
        &self,
        _tab: &str,
        _kind: DialogKind,
        _message: &str,
        _default_text: Option<&str>,
        _now: Instant,
    ) -> u64 {
        0
    }

    pub fn info(&self, _tab: &str) -> Option<DialogInfo> {
        None
    }

    pub fn status(&self, _tab: &str) -> Value {
        Value::Null
    }

    pub fn take(&self, _tab: &str) -> Result<DialogInfo, ToolError> {
        Err(ToolError::browser_unavailable("dialogs are not built yet"))
    }

    pub fn expire(&self, _now: Instant) -> Vec<(String, u64)> {
        Vec::new()
    }

    pub fn release_if(&self, _tab: &str, _id: u64) -> bool {
        false
    }

    pub fn held(&self) -> Vec<(String, DialogInfo)> {
        Vec::new()
    }
}

pub fn needs_page(_tool: &str) -> bool {
    false
}

pub fn dismisses_dialog(_tool: &str, _args: &Value) -> bool {
    false
}

pub fn dialog_decision(_access_on: bool, _acting_on_this_tab: bool) -> DialogDecision {
    DialogDecision::Native
}

pub fn expire_dialogs(_host: &dyn BrowserAgentHost, _now: Instant) -> usize {
    0
}

pub fn dismiss_if_held(_host: &dyn BrowserAgentHost, _tab: &str, _id: u64) -> bool {
    false
}
