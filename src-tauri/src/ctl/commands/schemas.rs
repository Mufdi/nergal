use serde_json::{Map, Value, json};

use crate::ctl::registry_args::object;

pub fn session_id_prop() -> Value {
    json!({"type": "string", "description": "A session id from session.list; defaults to the caller's own session"})
}

pub fn session_scoped(extra: Value, required: &[&str]) -> Value {
    let mut properties = match extra {
        Value::Object(map) => map,
        _ => Map::new(),
    };
    properties.insert("session_id".into(), session_id_prop());
    object(Value::Object(properties), required)
}

pub fn text(description: &str) -> Value {
    json!({"type": "string", "description": description})
}

pub fn workspace_id() -> Value {
    text("A workspace id from workspace.list")
}

pub fn index_prop() -> Value {
    json!({"type": "integer", "minimum": 0, "description": "Stash index from git.stash.list"})
}

pub fn number(description: &str, min: i64, max: i64) -> Value {
    json!({"type": "integer", "minimum": min, "maximum": max, "description": description})
}

pub const ANNOTATION_TYPES: [&str; 4] = ["comment", "replace", "delete", "insert"];

pub const ANNOTATION_MAX_BYTES: u64 = 8192;

fn bounded_text(description: &str) -> Value {
    json!({"type": "string", "maxLength": ANNOTATION_MAX_BYTES, "description": description})
}

pub fn annotation_fields() -> Value {
    json!({
        "type": {"type": "string", "enum": ANNOTATION_TYPES},
        "target": bounded_text("The text or step the note is attached to (at most 8192 bytes)"),
        "content": bounded_text("The note (at most 8192 bytes)"),
    })
}
