use serde_json::{Value, json};

use super::error::ToolError;

pub const NODE_LIMIT: usize = 300;
pub const NAME_LIMIT: usize = 80;
pub const TEXT_LIMIT: usize = 6000;
pub const RESULT_LIMIT: usize = 64 * 1024;

pub fn shape_snapshot(_raw: &str) -> Result<Value, ToolError> {
    Ok(json!({}))
}

pub fn shape_console(_raw: &str) -> Result<Value, ToolError> {
    Ok(json!({}))
}

/// `None` is the engine's `undefined`; `Some` is the JSON text of the returned value.
pub fn shape_evaluate(_json_text: Option<&str>) -> Value {
    json!({})
}
