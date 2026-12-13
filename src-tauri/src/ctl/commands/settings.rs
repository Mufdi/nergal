use serde_json::Value;

use crate::config::ConfigHandle;
use crate::ctl::CtlError;

/// Dedicated logic for keys with side effects, injected so tests never touch agent configs.
pub trait SideEffects: Send + Sync {
    fn apply(&self, key: &str, handle: &ConfigHandle, value: &Value) -> Result<(), String>;
}

pub fn list(_handle: &ConfigHandle) -> Value {
    unimplemented!(
        "agent-control-foundation 6.5: allowlisted keys as {{key, type, value, destructive}}"
    )
}

pub fn get(_handle: &ConfigHandle, _args: &Value) -> Result<Value, CtlError> {
    unimplemented!("agent-control-foundation 6.5: whole config or the value at a dot path")
}

pub fn set(
    _handle: &ConfigHandle,
    _effects: &dyn SideEffects,
    _args: &Value,
) -> Result<Value, CtlError> {
    unimplemented!(
        "agent-control-foundation 6.5: exact allowlist lookup, type check, write or side effect"
    )
}

#[cfg(test)]
#[path = "settings_tests.rs"]
mod tests;
