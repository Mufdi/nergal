use serde_json::{Map, Value};
use url::Url;

use super::key_spec::parse_key;
use super::tools::validate;

const ARGUMENT_MAX: usize = 80;
const CODE_MAX: usize = 160;
const PATH_MAX: usize = 120;
const URL_MAX: usize = 200;
const MAX_SUMMARY: usize = crate::ctl::redact::MAX_SUMMARY;

const SECRET_KEYS: [&str; 3] = ["text", "value", "values"];

/// A call that fails validation may carry a secret under a key the redaction does not know, so
/// only its key names are logged.
pub fn args_summary(tool: &str, args: &Value) -> String {
    if validate(tool, args).is_err() {
        return finish(&keys_only(args).to_string());
    }
    let mut value = args.clone();
    if matches!(
        tool,
        "browser_type" | "browser_dialog" | "browser_fill" | "browser_select"
    ) {
        hide_secret_keys(&mut value);
    }
    if let Some(map) = value.as_object_mut() {
        match tool {
            "browser_press_key" => redact_key(map),
            "browser_evaluate" => keep_code_start(map),
            "browser_navigate" | "browser_tabs" => redact_url(map),
            "browser_upload" => cut_each(map, "paths", PATH_MAX),
            _ => {}
        }
        cap_remaining(map);
    }
    finish(&value.to_string())
}

fn keys_only(args: &Value) -> Value {
    match args {
        Value::Object(map) => {
            serde_json::json!({"invalid_args_keys": map.keys().take(20).map(|key| cut(key, 40)).collect::<Vec<_>>()})
        }
        _ => serde_json::json!({"invalid_args_keys": []}),
    }
}

fn hide_secret_keys(value: &mut Value) {
    match value {
        Value::Object(map) => {
            for (key, item) in map.iter_mut() {
                if SECRET_KEYS.contains(&key.as_str()) {
                    hide_value(item);
                } else {
                    hide_secret_keys(item);
                }
            }
        }
        Value::Array(items) => items.iter_mut().for_each(hide_secret_keys),
        _ => {}
    }
}

fn finish(text: &str) -> String {
    let visible = crate::ctl::redact::visible(text);
    if visible.chars().count() <= MAX_SUMMARY {
        return visible;
    }
    let kept: String = visible.chars().take(MAX_SUMMARY - 1).collect();
    format!("{kept}…")
}

fn cut(text: &str, max: usize) -> String {
    text.chars().take(max).collect()
}

fn limit_of(key: &str) -> usize {
    match key {
        "code" => CODE_MAX,
        "paths" => PATH_MAX,
        "url" => URL_MAX,
        _ => ARGUMENT_MAX,
    }
}

fn cap_remaining(map: &mut Map<String, Value>) {
    for (key, value) in map.iter_mut() {
        cap_value(value, limit_of(key));
    }
}

fn cap_value(value: &mut Value, max: usize) {
    match value {
        Value::String(text) => {
            if text.chars().count() > max {
                *text = cut(text, max);
            }
        }
        Value::Array(items) => items.iter_mut().for_each(|item| cap_value(item, max)),
        Value::Object(map) => map
            .iter_mut()
            .for_each(|(key, item)| cap_value(item, limit_of(key).min(max))),
        _ => {}
    }
}

fn length_only(text: &str) -> String {
    match text.chars().count() {
        1 => "<1 char>".to_string(),
        count => format!("<{count} chars>"),
    }
}

fn hide_value(value: &mut Value) {
    match value {
        Value::String(text) => *text = length_only(text),
        Value::Number(number) => *value = Value::String(length_only(&number.to_string())),
        Value::Array(items) => items.iter_mut().for_each(hide_value),
        Value::Object(map) => map.values_mut().for_each(hide_value),
        _ => {}
    }
}

fn cut_each(map: &mut Map<String, Value>, key: &str, max: usize) {
    if let Some(Value::Array(items)) = map.get_mut(key) {
        for item in items {
            if let Value::String(text) = item {
                *text = cut(text, max);
            }
        }
    }
}

fn redact_key(map: &mut Map<String, Value>) {
    let Some(value) = map.get_mut("key") else {
        return;
    };
    let Value::String(spec) = value else {
        hide_value(value);
        return;
    };
    let Ok(parsed) = parse_key(spec) else {
        *spec = length_only(spec);
        return;
    };
    let only_shift = !(parsed.ctrl || parsed.alt || parsed.meta);
    if only_shift && parsed.key.chars().count() == 1 {
        *spec = "<1 char>".to_string();
    }
}

fn keep_code_start(map: &mut Map<String, Value>) {
    let Some(Value::String(code)) = map.get_mut("code") else {
        return;
    };
    let length = code.chars().count();
    *code = cut(code, CODE_MAX);
    map.insert("code_length".to_string(), Value::from(length));
}

fn redact_url(map: &mut Map<String, Value>) {
    let Some(Value::String(raw)) = map.get_mut("url") else {
        return;
    };
    *raw = match Url::parse(raw) {
        Ok(mut url) => {
            let _ = url.set_username("");
            let _ = url.set_password(None);
            url.set_query(None);
            url.set_fragment(None);
            cut(url.as_str(), URL_MAX)
        }
        Err(_) => cut(
            &strip_userinfo(raw.split(['?', '#']).next().unwrap_or("")),
            URL_MAX,
        ),
    };
}

/// A string `Url::parse` refused can still carry `user:secret@` in its authority.
fn strip_userinfo(raw: &str) -> String {
    let start = match raw.find("://") {
        Some(at) => at + 3,
        None if raw.starts_with("//") => 2,
        None => 0,
    };
    let end = raw[start..].find('/').map_or(raw.len(), |at| start + at);
    match raw[start..end].rfind('@') {
        Some(at) => format!("{}{}", &raw[..start], &raw[start + at + 1..]),
        None => raw.to_string(),
    }
}
