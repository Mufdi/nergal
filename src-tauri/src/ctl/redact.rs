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

pub fn bounded_label(label: &str) -> String {
    label.chars().take(MAX_LABEL).collect()
}

#[cfg(test)]
#[path = "redact_tests.rs"]
mod tests;
