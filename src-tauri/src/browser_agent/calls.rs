use serde_json::{Map, Value, json};

use super::host::EngineCall;

pub const RUNTIME_WORLD: &str = "nergal-agent";

const NO_RUNTIME: &str = r#"'{"ok":false,"error":"no_runtime"}'"#;

/// The body is a constant per entry. Everything the agent supplied travels in `args`, which the
/// engine binds as named variables, so agent text is never part of script text.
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

/// The agent's code is the whole body, so a trailing `//` comment is harmless and `await` works.
pub fn evaluate_call(code: &str) -> EngineCall {
    EngineCall {
        body: code.to_string(),
        args: json!({}),
        world: None,
    }
}

fn console_body() -> String {
    format!(
        "return typeof window[name] === \"undefined\" ? {NO_RUNTIME} : window[name].read(after, level, limit);"
    )
}

/// The runtime entries and the console recorder return their JSON as one string, which the engine
/// hands over as that text. Every other call (`browser_evaluate`) returns its value as JSON, so
/// a string result keeps its quotes.
pub fn returns_json_text(call: &EngineCall) -> bool {
    call.world.is_some() || call.body == console_body()
}

pub fn console_call(recorder: &str, args: &Value) -> EngineCall {
    EngineCall {
        body: console_body(),
        args: json!({
            "name": recorder,
            "after": args.get("after").cloned().unwrap_or(json!(0)),
            "level": args.get("level").cloned().unwrap_or(Value::Null),
            "limit": args.get("limit").cloned().unwrap_or(json!(50)),
        }),
        world: None,
    }
}
