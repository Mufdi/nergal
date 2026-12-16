use serde_json::{Map, Value, json};

use super::host::EngineCall;

pub const RUNTIME_WORLD: &str = "nergal-agent";
pub const CONSOLE_NAME: &str = "__nergalConsole";

const EVALUATE_BODY: &str = include_str!("evaluate_body.js");
const CONSOLE_BODY: &str = include_str!("console_body.js");
const CODE_PLACEHOLDER: &str = "__NERGAL_AGENT_CODE__";
const LEVEL_PLACEHOLDER: &str = "__NERGAL_LEVEL__";

const NO_RUNTIME: &str = r#"'{"ok":false,"error":"no_runtime"}'"#;

/// The body is a constant per entry. Everything the agent supplied travels in `args`, which the
/// engine receives as one JSON string that a constant prefix destructures, so agent text is
/// never part of script text.
pub fn runtime_call(entry: &str, params: Vec<(&str, Value)>) -> EngineCall {
    let names: Vec<&str> = params.iter().map(|(name, _)| *name).collect();
    let body = format!(
        "return typeof __nergalAgent === \"undefined\" ? {NO_RUNTIME} : __nergalAgent.{entry}({});",
        names.join(", ")
    );
    let args: Map<String, Value> = params
        .into_iter()
        .map(|(name, value)| (name.to_string(), value))
        .collect();
    EngineCall {
        body,
        args: Value::Object(args),
        world: Some(RUNTIME_WORLD.to_string()),
    }
}

/// The host-level evaluate call carries the agent's code as the whole body, which the fakes run
/// as is. The engine path wraps it with `evaluate_script`.
pub fn evaluate_call(code: &str) -> EngineCall {
    EngineCall {
        body: code.to_string(),
        args: json!({}),
        world: None,
    }
}

/// Runs the agent's code and returns its value only through the recorder's `capture`, which
/// serializes with the `JSON.stringify` the recorder saved before any page script ran and cuts
/// the text to the result limit. The page decides what the code returns (a getter can build a
/// gigabyte string), so the bound has to hold before the value leaves the page. A failure leaves
/// as a short primitive string the recorder builds, because the page controls the error object.
pub fn evaluate_script(code: &str) -> String {
    EVALUATE_BODY.replacen(CODE_PLACEHOLDER, code, 1)
}

/// The main world is the page's, so this body parses nothing and names the recorder literally:
/// `after` and `limit` travel as numbers and `level` as a string, the only kinds the engine
/// takes, and an absent `level` means no filter.
pub fn console_call(args: &Value) -> EngineCall {
    let after = args.get("after").and_then(Value::as_f64).unwrap_or(0.0);
    let limit = args.get("limit").and_then(Value::as_f64).unwrap_or(50.0);
    let mut carried = Map::new();
    carried.insert("after".into(), json!(after));
    carried.insert("limit".into(), json!(limit));
    let level = args.get("level").and_then(Value::as_str);
    if let Some(level) = level {
        carried.insert("level".into(), json!(level));
    }
    EngineCall {
        body: CONSOLE_BODY.replacen(LEVEL_PLACEHOLDER, level_name(level), 1),
        args: Value::Object(carried),
        world: None,
    }
}

fn level_name(level: Option<&str>) -> &'static str {
    if level.is_some() { "level" } else { "null" }
}
