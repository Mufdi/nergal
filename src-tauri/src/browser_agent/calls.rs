use serde_json::{Map, Value, json};

use super::host::EngineCall;

pub const RUNTIME_WORLD: &str = "nergal-agent";
pub const CONSOLE_NAME: &str = "__nergalConsole";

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

/// The agent's code is the whole body, so a trailing `//` comment is harmless and `await` works.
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
/// gigabyte string), so the bound has to hold before the value leaves the page.
pub fn evaluate_script(code: &str) -> String {
    format!(
        "if (typeof window.{CONSOLE_NAME} === \"undefined\") {{ throw new Error(\"the page runtime is not installed, so the result cannot be bounded\"); }}\n\
         const __nergalValue = await (async () => {{\n{code}\n}})();\n\
         return window.{CONSOLE_NAME}.capture(__nergalValue);"
    )
}

pub fn console_call(recorder: &str, args: &Value) -> EngineCall {
    EngineCall {
        body: format!(
            "return typeof window[name] === \"undefined\" ? {NO_RUNTIME} : window[name].readCapped(after, level, limit);"
        ),
        args: json!({
            "name": recorder,
            "after": args.get("after").cloned().unwrap_or(json!(0)),
            "level": args.get("level").cloned().unwrap_or(Value::Null),
            "limit": args.get("limit").cloned().unwrap_or(json!(50)),
        }),
        world: None,
    }
}
