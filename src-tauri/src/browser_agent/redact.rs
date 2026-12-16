use serde_json::{Map, Value};
use url::Url;

const ARGUMENT_MAX: usize = 80;
const CODE_MAX: usize = 160;
const PATH_MAX: usize = 120;
const URL_MAX: usize = 200;

pub fn args_summary(tool: &str, args: &Value) -> String {
    let mut value = args.clone();
    if let Some(map) = value.as_object_mut() {
        cut_plain_strings(map);
        match tool {
            "browser_type" => hide(map, "text"),
            "browser_dialog" => hide(map, "text"),
            "browser_fill" => hide_fill_values(map),
            "browser_select" => {
                hide(map, "value");
                hide_each(map, "values");
            }
            "browser_press_key" => redact_key(map),
            "browser_evaluate" => keep_code_start(map),
            "browser_navigate" | "browser_tabs" => redact_url(map),
            "browser_upload" => cut_each(map, "paths", PATH_MAX),
            _ => {}
        }
    }
    value.to_string()
}

fn cut(text: &str, max: usize) -> String {
    text.chars().take(max).collect()
}

fn cut_plain_strings(map: &mut Map<String, Value>) {
    for (key, value) in map.iter_mut() {
        if matches!(key.as_str(), "code" | "paths" | "url" | "key") {
            continue;
        }
        cut_value(value);
    }
}

fn cut_value(value: &mut Value) {
    match value {
        Value::String(text) => *text = cut(text, ARGUMENT_MAX),
        Value::Array(items) => items.iter_mut().for_each(cut_value),
        Value::Object(map) => map.values_mut().for_each(cut_value),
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
    if let Value::String(text) = value {
        *text = length_only(text);
    }
}

fn hide(map: &mut Map<String, Value>, key: &str) {
    if let Some(value) = map.get_mut(key) {
        hide_value(value);
    }
}

fn hide_each(map: &mut Map<String, Value>, key: &str) {
    if let Some(Value::Array(items)) = map.get_mut(key) {
        items.iter_mut().for_each(hide_value);
    }
}

fn hide_fill_values(map: &mut Map<String, Value>) {
    let Some(Value::Array(fields)) = map.get_mut("fields") else {
        return;
    };
    for field in fields {
        if let Some(entry) = field.as_object_mut() {
            hide(entry, "value");
        }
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
    let Some(Value::String(spec)) = map.get_mut("key") else {
        return;
    };
    let (modifiers, key) = match spec.strip_suffix('+') {
        Some(rest) => (rest.strip_suffix('+').unwrap_or(rest), "+"),
        None => spec.rsplit_once('+').unwrap_or(("", spec.as_str())),
    };
    let only_shift = modifiers.split('+').all(|m| m.is_empty() || m == "Shift");
    if only_shift && key.chars().count() == 1 {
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
        Err(_) => cut(raw.split(['?', '#']).next().unwrap_or(""), URL_MAX),
    };
}
