use serde_json::{Map, Value, json};

use super::error::ToolError;

pub const NODE_LIMIT: usize = 300;
pub const NAME_LIMIT: usize = 80;
pub const TEXT_LIMIT: usize = 6000;
pub const RESULT_LIMIT: usize = 64 * 1024;
pub const ENTRY_TEXT_LIMIT: usize = 500;
pub const ENTRY_LIMIT: usize = 200;

/// Room for the fields the runner adds after shaping (tab id, url, origin, title).
const ENVELOPE_MARGIN: usize = 4 * 1024;

pub const TITLE_LIMIT: usize = 512;
pub const URL_LIMIT: usize = 2048;

const TEXT_FIELDS: [&str; 5] = ["ref", "role", "value", "href", "input_type"];
const FLAG_FIELDS: [&str; 2] = ["checked", "disabled"];

pub fn cut_chars(text: &str, max: usize) -> (String, bool) {
    match text.char_indices().nth(max) {
        Some((end, _)) => (text[..end].to_string(), true),
        None => (text.to_string(), false),
    }
}

fn parse_runtime(raw: &str) -> Result<Value, ToolError> {
    let parsed: Value = serde_json::from_str(raw)
        .map_err(|_| ToolError::snapshot_failed("the page runtime returned invalid JSON"))?;
    if parsed["ok"] != true {
        let reason = parsed["error"].as_str().unwrap_or("unknown error");
        return Err(ToolError::snapshot_failed(format!(
            "the page runtime failed: {reason}"
        )));
    }
    Ok(parsed)
}

fn shape_node(node: &Value, truncated: &mut bool) -> Option<Value> {
    let source = node.as_object()?;
    let mut shaped = Map::new();
    for key in TEXT_FIELDS {
        if let Some(text) = source.get(key).and_then(Value::as_str) {
            shaped.insert(key.to_string(), Value::String(text.to_string()));
        }
    }
    for key in FLAG_FIELDS {
        if let Some(flag) = source.get(key).and_then(Value::as_bool) {
            shaped.insert(key.to_string(), Value::Bool(flag));
        }
    }
    if let Some(name) = source.get("name").and_then(Value::as_str) {
        let (name, cut) = cut_chars(name, NAME_LIMIT);
        *truncated |= cut;
        shaped.insert("name".to_string(), Value::String(name));
    }
    Some(Value::Object(shaped))
}

/// Re-parses the runtime's JSON and keeps only whitelisted fields, so a page cannot add its own
/// keys to the result, then enforces the node, name, text and size limits.
pub fn shape_snapshot(raw: &str) -> Result<Value, ToolError> {
    let parsed = parse_runtime(raw)?;
    let mut truncated = parsed["truncated"] == true;

    let mut nodes: Vec<Value> = parsed["nodes"]
        .as_array()
        .map(|list| {
            list.iter()
                .filter_map(|node| shape_node(node, &mut truncated))
                .collect()
        })
        .unwrap_or_default();
    if nodes.len() > NODE_LIMIT {
        nodes.truncate(NODE_LIMIT);
        truncated = true;
    }

    let mut result = Map::new();
    result.insert("ok".to_string(), Value::Bool(true));
    result.insert("untrusted".to_string(), Value::Bool(true));
    if let Some(text) = parsed["text"].as_str() {
        let (text, cut) = cut_chars(text, TEXT_LIMIT);
        truncated |= cut;
        result.insert("text".to_string(), Value::String(text));
    }

    let budget = RESULT_LIMIT - ENVELOPE_MARGIN;
    let mut size = Value::Object(result.clone()).to_string().len() + 64;
    let mut kept = Vec::with_capacity(nodes.len());
    for node in nodes {
        let len = node.to_string().len() + 1;
        if size + len > budget {
            truncated = true;
            break;
        }
        size += len;
        kept.push(node);
    }
    result.insert("nodes".to_string(), Value::Array(kept));
    result.insert("truncated".to_string(), Value::Bool(truncated));
    Ok(Value::Object(result))
}

pub fn shape_console(raw: &str) -> Result<Value, ToolError> {
    let parsed = parse_runtime(raw)?;
    let mut truncated = parsed["truncated"] == true;
    let entries: Vec<Value> = parsed["entries"]
        .as_array()
        .map(|list| {
            list.iter()
                .take(ENTRY_LIMIT)
                .filter_map(|entry| {
                    let source = entry.as_object()?;
                    let (text, cut) = cut_chars(source.get("text")?.as_str()?, ENTRY_TEXT_LIMIT);
                    truncated |= cut;
                    Some(json!({
                        "id": source.get("id")?.as_u64()?,
                        "level": source.get("level")?.as_str()?,
                        "text": text,
                    }))
                })
                .collect()
        })
        .unwrap_or_default();
    let mut result = json!({
        "ok": true,
        "untrusted": true,
        "entries": entries,
        "next": parsed["next"].as_u64().unwrap_or(1),
        "truncated": truncated,
    });
    if let Some(document) = parsed
        .get("document")
        .filter(|d| d.is_string() || d.is_number())
    {
        result["document"] = document.clone();
    }
    Ok(result)
}

/// `None` is the engine's `undefined`; `Some` is the JSON text of the returned value.
pub fn shape_evaluate(json_text: Option<&str>) -> Value {
    let (result, truncated) = match json_text {
        None => (Value::Null, false),
        Some(text) if text.len() > RESULT_LIMIT => {
            let mut end = RESULT_LIMIT;
            while !text.is_char_boundary(end) {
                end -= 1;
            }
            (Value::String(text[..end].to_string()), true)
        }
        Some(text) => (
            serde_json::from_str(text).unwrap_or_else(|_| Value::String(text.to_string())),
            false,
        ),
    };
    json!({
        "ok": true,
        "untrusted": true,
        "result": result,
        "truncated": truncated,
    })
}

pub fn page_title(title: &str) -> String {
    cut_chars(title, TITLE_LIMIT).0
}

pub fn page_url(url: &str) -> String {
    cut_chars(url, URL_LIMIT).0
}

/// Drops trailing snapshot nodes until the whole result, envelope fields included, is under the limit.
pub fn fit_result(result: &mut Value) {
    while result.to_string().len() >= RESULT_LIMIT {
        let Some(nodes) = result.get_mut("nodes").and_then(Value::as_array_mut) else {
            return;
        };
        if nodes.pop().is_none() {
            return;
        }
        result["truncated"] = Value::Bool(true);
    }
}
