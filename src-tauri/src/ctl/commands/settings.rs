use serde_json::{Value, json};

use super::settable::{self, Route};
use crate::config::{Config, ConfigHandle};
use crate::ctl::CtlError;
use crate::ctl::redact::mask_secret_leaves;

/// Dedicated logic for keys with side effects, injected so tests never touch agent configs.
pub trait SideEffects: Send + Sync {
    fn apply(&self, key: &str, handle: &ConfigHandle, value: &Value) -> Result<(), String>;
}

fn config_json(handle: &ConfigHandle) -> Value {
    mask_secret_leaves(&serde_json::to_value(handle.load_read_only()).unwrap_or(Value::Null))
}

fn at_path<'a>(root: &'a Value, path: &str) -> Option<&'a Value> {
    path.split('.').try_fold(root, |node, part| node.get(part))
}

pub fn list(handle: &ConfigHandle) -> Value {
    let config = config_json(handle);
    let entries: Vec<Value> = settable::SETTABLE
        .iter()
        .map(|setting| {
            json!({
                "key": setting.path,
                "type": setting.kind.type_name(),
                "value": at_path(&config, setting.path).cloned().unwrap_or(Value::Null),
                "destructive": setting.destructive,
            })
        })
        .collect();
    Value::Array(entries)
}

pub fn get(handle: &ConfigHandle, args: &Value) -> Result<Value, CtlError> {
    let config = config_json(handle);
    let Some(key) = args.get("key").and_then(Value::as_str) else {
        return Ok(json!({ "value": config }));
    };
    match at_path(&config, key) {
        Some(value) => Ok(json!({ "key": key, "value": value })),
        None => Err(CtlError::new(
            "unknown_setting",
            format!("no setting named `{key}`"),
        )),
    }
}

fn refuse_unlisted(key: &str) -> CtlError {
    if let Some(hint) = settable::refusal_hint(key) {
        return CtlError::new("not_settable", format!("`{key}` cannot be set here"))
            .with_hint(hint);
    }
    let defaults = serde_json::to_value(Config::default()).unwrap_or(Value::Null);
    if at_path(&defaults, key).is_some() {
        CtlError::new(
            "not_settable",
            format!("`{key}` is not on the settable list"),
        )
        .with_hint("run settings.list to see what can be set")
    } else {
        CtlError::new("unknown_setting", format!("no setting named `{key}`"))
    }
}

fn set_at_path(root: &mut Value, path: &str, value: Value) -> Option<()> {
    let mut parts: Vec<&str> = path.split('.').collect();
    let last = parts.pop()?;
    let mut node = root;
    for part in parts {
        node = node.get_mut(part)?;
    }
    node.as_object_mut()?.insert(last.to_string(), value);
    Some(())
}

/// Everything about a write that does not depend on the config on disk, so the precheck can
/// refuse before a dialog and the executor can check again after it.
pub fn validate(args: &Value) -> Result<(&'static settable::SettableKey, Value), CtlError> {
    let key = args
        .get("key")
        .and_then(Value::as_str)
        .ok_or_else(|| CtlError::new("invalid_args", "`key` is required"))?;
    let value = args
        .get("value")
        .cloned()
        .ok_or_else(|| CtlError::new("invalid_args", "`value` is required"))?;
    let setting = settable::lookup(key).ok_or_else(|| refuse_unlisted(key))?;
    if !setting.kind.accepts(&value) {
        return Err(CtlError::new(
            "invalid_args",
            format!(
                "`{key}` expects a value of type {}",
                setting.kind.type_name()
            ),
        ));
    }

    let integer = value.as_i64().or_else(|| value.as_u64().map(|_| i64::MAX));
    if let (Some((low, high)), Some(number)) = (setting.range, integer)
        && !(low..=high).contains(&number)
    {
        return Err(CtlError::new(
            "invalid_args",
            format!("`{key}` must be between {low} and {high}"),
        ));
    }
    if setting.path == "summary.translation_language"
        && let Some(language) = value.as_str()
        && !crate::mcp::summary::translate::valid_language(language.trim())
    {
        return Err(CtlError::new(
            "invalid_args",
            crate::mcp::summary::translate::BAD_LANGUAGE,
        ));
    }
    if setting.path == "scratchpad_path"
        && let Some(path) = value.as_str()
    {
        super::integrations::check_scratchpad_path(path)?;
    }
    Ok((setting, value))
}

pub fn set(
    handle: &ConfigHandle,
    effects: &dyn SideEffects,
    args: &Value,
) -> Result<Value, CtlError> {
    let (setting, value) = validate(args)?;
    let key = setting.path;

    let outcome = match setting.route {
        Route::SideEffect => effects.apply(key, handle, &value),
        Route::Plain => handle.update(|config| {
            let mut tree = serde_json::to_value(&*config).map_err(|e| e.to_string())?;
            set_at_path(&mut tree, key, value.clone())
                .ok_or_else(|| format!("`{key}` is not in the config"))?;
            *config = serde_json::from_value::<Config>(tree)
                .map_err(|e| format!("`{key}` rejects that value: {e}"))?;
            Ok(())
        }),
    };
    outcome.map_err(|message| CtlError::new("failed", message))?;
    Ok(json!({ "key": key, "value": value }))
}

#[cfg(test)]
#[path = "settings_tests.rs"]
mod tests;
