use serde_json::{Map, Value};

const MAX_STRING: usize = 80;
const MAX_SUMMARY: usize = 400;
const MAX_COMMAND: usize = 64;
const MAX_LABEL: usize = 80;
const SECRET_SEGMENTS: [&str; 4] = ["key", "token", "secret", "password"];

fn looks_secret(name: &str) -> bool {
    name.split(['_', '.', '-'])
        .any(|segment| SECRET_SEGMENTS.contains(&segment.to_ascii_lowercase().as_str()))
}

fn cut(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let kept: String = text.chars().take(max).collect();
    format!("{kept}…")
}

fn scrub(value: &Value) -> Value {
    match value {
        Value::String(text) => Value::String(cut(text, MAX_STRING)),
        Value::Array(items) => Value::Array(items.iter().map(scrub).collect()),
        Value::Object(map) => Value::Object(scrub_map(map, false)),
        other => other.clone(),
    }
}

fn scrub_map(map: &Map<String, Value>, keep_key: bool) -> Map<String, Value> {
    map.iter()
        .map(|(name, value)| {
            let masked = looks_secret(name) && !(keep_key && name == "key");
            let value = if masked {
                Value::String("***".into())
            } else {
                scrub(value)
            };
            (name.clone(), value)
        })
        .collect()
}

pub fn args_summary(command: &str, args: &Value) -> String {
    let names_a_setting = matches!(command, "settings.get" | "settings.set");
    let scrubbed = match args {
        Value::Object(map) => {
            let mut out = scrub_map(map, names_a_setting);
            let secret_setting = command == "settings.set"
                && map
                    .get("key")
                    .and_then(Value::as_str)
                    .is_some_and(looks_secret);
            if secret_setting && out.contains_key("value") {
                out.insert("value".into(), Value::String("***".into()));
            }
            Value::Object(out)
        }
        other => scrub(other),
    };
    let text = scrubbed.to_string();
    if text.chars().count() <= MAX_SUMMARY {
        return text;
    }
    let kept: String = text.chars().take(MAX_SUMMARY - 1).collect();
    format!("{kept}…")
}

/// A command name that is not a registry entry is attacker-chosen text.
pub fn bounded_command(name: &str) -> String {
    name.chars()
        .flat_map(|c| {
            if c.is_control() {
                c.escape_default().collect::<Vec<_>>()
            } else {
                vec![c]
            }
        })
        .take(MAX_COMMAND)
        .collect()
}

fn is_unsafe_char(c: char) -> bool {
    c.is_control()
        || matches!(
            c,
            '\u{200B}'..='\u{200F}'
                | '\u{202A}'..='\u{202E}'
                | '\u{2066}'..='\u{2069}'
                | '\u{061C}'
                | '\u{FEFF}'
        )
}

/// A session label is the name its own agent chose; control and bidi characters would let
/// it disguise itself in the log and the dialog.
pub fn bounded_label(label: &str) -> String {
    label
        .chars()
        .filter(|c| !is_unsafe_char(*c))
        .take(MAX_LABEL)
        .collect()
}

fn visible(text: &str) -> String {
    text.chars()
        .flat_map(|c| {
            if is_unsafe_char(c) {
                format!("\\u{{{:x}}}", c as u32).chars().collect::<Vec<_>>()
            } else {
                vec![c]
            }
        })
        .collect()
}

const CONFIRM_FREE_TEXT: usize = 200;
const CONFIRM_ESCALATION_TEXT: usize = 500;
const CONFIRM_BODY: usize = 1500;
const ESCALATION_KEYS: [&str; 9] = [
    "enabled",
    "free_mode",
    "key",
    "value",
    "launch_options",
    "permission_preset",
    "allow_skip_in_cycle",
    "startup_command",
    "agent",
];

fn ordered(map: &Map<String, Value>) -> Vec<(&String, &Value)> {
    let lead = ESCALATION_KEYS
        .iter()
        .filter_map(|name| map.get_key_value(*name));
    let rest = map
        .iter()
        .filter(|(name, _)| !ESCALATION_KEYS.contains(&name.as_str()));
    lead.chain(rest).collect()
}

fn render(name: &str, value: &Value) -> String {
    match value {
        Value::String(text) => {
            let limit = if ESCALATION_KEYS.contains(&name) {
                CONFIRM_ESCALATION_TEXT
            } else {
                CONFIRM_FREE_TEXT
            };
            format!("\"{}\"", cut(&visible(text), limit))
        }
        Value::Object(map) => {
            let pairs: Vec<String> = ordered(map)
                .into_iter()
                .map(|(key, inner)| format!("{}: {}", visible(key), render(key, inner)))
                .collect();
            format!("{{{}}}", pairs.join(", "))
        }
        Value::Array(items) => {
            let rendered: Vec<String> = items.iter().map(|item| render(name, item)).collect();
            format!("[{}]", rendered.join(", "))
        }
        other => other.to_string(),
    }
}

/// Dangerous fields lead and free text is cut, so a long prompt cannot push them out of view.
pub fn confirm_args(args: &Value) -> String {
    let text = match args {
        Value::Object(map) => ordered(map)
            .into_iter()
            .map(|(key, value)| format!("{}: {}", visible(key), render(key, value)))
            .collect::<Vec<_>>()
            .join("\n"),
        other => render("", other),
    };
    cut(&text, CONFIRM_BODY)
}

#[cfg(test)]
#[path = "redact_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "redact_confirm_tests.rs"]
mod confirm_tests;
