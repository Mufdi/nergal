//! Read-only check of whether Codex trusts and runs Nergal's hooks.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HookStatus {
    Ok,
    NeedsAttention,
    Unknown,
}

// The probe wiring lands with the Green step; until then only tests call these.
#[cfg_attr(not(test), allow(dead_code))]
pub fn classify(_hooks_list_result: &Value) -> HookStatus {
    HookStatus::Unknown
}

#[cfg_attr(not(test), allow(dead_code))]
pub fn hooks_feature_enabled(_feature_list_result: &Value) -> Option<bool> {
    None
}

#[cfg_attr(not(test), allow(dead_code))]
pub fn classify_with_feature(
    _hooks_list_result: &Value,
    _feature_enabled: Option<bool>,
) -> HookStatus {
    HookStatus::Unknown
}

#[cfg_attr(not(test), allow(dead_code))]
pub fn probe(_codex_bin: &Path, _home: &Path, _timeout: Duration) -> HookStatus {
    HookStatus::Unknown
}

/// Folds requests that arrive while a run is in flight into one rerun.
#[cfg_attr(not(test), allow(dead_code))]
pub struct ProbeRunner {
    job: Arc<dyn Fn() + Send + Sync>,
}

#[cfg_attr(not(test), allow(dead_code))]
impl ProbeRunner {
    pub fn new(job: Arc<dyn Fn() + Send + Sync>) -> Self {
        Self { job }
    }

    pub fn request(&self) {
        (self.job)();
    }
}

#[cfg(test)]
#[path = "hook_trust_tests.rs"]
mod hook_trust_tests;
