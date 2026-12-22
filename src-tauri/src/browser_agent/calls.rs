use serde_json::{Map, Value, json};

use super::host::{EngineCall, EngineValue, HostError};

pub const RUNTIME_WORLD: &str = "nergal-agent";
pub const CONSOLE_NAME: &str = "__nergalConsole";

const EVALUATE_BODY: &str = include_str!("evaluate_body.js");
const CONSOLE_BODY: &str = include_str!("console_body.js");
const CODE_PLACEHOLDER: &str = "__NERGAL_AGENT_CODE__";
const LEVEL_PLACEHOLDER: &str = "__NERGAL_LEVEL__";

pub const EVALUATION_ID: &str = "__nergalId";
const LEVELS: [&str; 5] = ["log", "info", "warn", "error", "debug"];
const REPLY_LIMIT: usize = 4 * 1024 * 1024;
const RECORDER_MISSING: &str =
    "script error: the page runtime is not installed, so the result cannot be bounded";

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

/// Runs the agent's code and leaves its outcome in the recorder under `__nergalId`: the value
/// serialized with the `JSON.stringify` the recorder saved before any page script ran and cut to
/// the result limit, or a short error text the recorder builds, because the page controls the
/// error object. The call's own completion value is a constant nobody reads: WebKit hands it
/// back through the page's `Promise.prototype.then`, so a page can replace it with any size
/// (measured on 2.50.4). `take_script` reads the outcome back as a primitive.
pub fn evaluate_script(code: &str) -> String {
    EVALUATE_BODY.replacen(CODE_PLACEHOLDER, code, 1)
}

pub fn take_script(id: u64) -> String {
    format!(
        "typeof window.{CONSOLE_NAME} === \"undefined\" ? \"m\" : window.{CONSOLE_NAME}.take({id})"
    )
}

/// The recorder's tag decides what the outcome is: `v` a value, `u` no value, `e` an error text,
/// `m` no recorder, anything else a result that was never kept.
pub fn settle_evaluation(text: &str) -> Result<EngineValue, HostError> {
    let mut chars = text.chars();
    match chars.next() {
        Some('v') => Ok(EngineValue::Json(chars.as_str().to_string())),
        Some('u') => Ok(EngineValue::Undefined),
        Some('e') => Err(HostError::Engine(chars.as_str().to_string())),
        Some('m') => Err(HostError::Engine(RECORDER_MISSING.to_string())),
        _ => Err(HostError::Engine(
            "the page kept no result for this call".to_string(),
        )),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CallState {
    Pending,
    Done,
    Gone,
    Failed(HostError),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EvalStep {
    Settled(Result<EngineValue, HostError>),
    Wait,
}

/// A kept outcome settles whatever state the launch is in, because the page may finish its work
/// and break the launch's own completion (a `Promise.prototype.then` it replaced). Without one,
/// a pending launch keeps waiting and a finished one explains why nothing was kept.
pub fn evaluation_step(state: CallState, take_reply: &str) -> EvalStep {
    if matches!(take_reply.chars().next(), Some('v' | 'u' | 'e')) {
        return EvalStep::Settled(settle_evaluation(take_reply));
    }
    match state {
        CallState::Pending => EvalStep::Wait,
        CallState::Done => EvalStep::Settled(settle_evaluation(take_reply)),
        CallState::Gone => EvalStep::Settled(Err(HostError::DocumentGone)),
        CallState::Failed(error) => EvalStep::Settled(Err(error)),
    }
}

/// The recorder builds every reply bounded, so a longer one means the page stands in for it.
pub fn bound_reply(text: String) -> Result<String, HostError> {
    if text.len() > REPLY_LIMIT {
        return Err(HostError::Engine(
            "the page answered with more text than the browser tools accept".to_string(),
        ));
    }
    Ok(text)
}

/// A main-world call runs as one synchronous script whose reply is a primitive string, which
/// the page's `then` never touches. The arguments become literals of the numbers and strings the
/// code itself built.
pub fn main_world_script(call: &EngineCall) -> Result<String, HostError> {
    let mut names = Vec::new();
    let mut literals = Vec::new();
    if let Value::Object(map) = &call.args {
        let mut entries: Vec<_> = map.iter().collect();
        entries.sort_by_key(|(name, _)| name.as_str());
        for (name, value) in entries {
            let literal = match value {
                Value::Number(number) if number.as_f64().is_some_and(f64::is_finite) => {
                    number.as_f64().map(|n| n.to_string())
                }
                Value::String(text) => serde_json::to_string(text).ok(),
                _ => None,
            };
            let Some(literal) = literal else {
                return Err(HostError::Engine(format!(
                    "`{name}` must be a number or a string"
                )));
            };
            names.push(name.as_str());
            literals.push(literal);
        }
    }
    Ok(format!(
        "(function ({}) {{\n{}\n}})({})",
        names.join(", "),
        call.body,
        literals.join(", ")
    ))
}

/// The main world is the page's, so this body parses nothing and names the recorder literally:
/// `after` and `limit` travel as numbers and `level` as a string, and an absent `level` means no
/// filter. A level outside the recorder's own set matches no entry, so it travels as an empty
/// string and no agent text reaches the script.
pub fn console_call(args: &Value) -> EngineCall {
    let after = args.get("after").and_then(Value::as_f64).unwrap_or(0.0);
    let limit = args.get("limit").and_then(Value::as_f64).unwrap_or(50.0);
    let mut carried = Map::new();
    carried.insert("after".into(), json!(after));
    carried.insert("limit".into(), json!(limit));
    let level = args
        .get("level")
        .and_then(Value::as_str)
        .map(|level| if LEVELS.contains(&level) { level } else { "" });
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
