use super::*;
use crate::config::AgentControlConfig;
use crate::ctl::commands::settable::{NOT_SETTABLE, SETTABLE, lookup};
use crate::ctl::fake_host::{TestEnv, read_config};
use serde_json::json;
use std::sync::Mutex;

#[derive(Default)]
struct Recorder {
    calls: Mutex<Vec<(String, Value)>>,
}

impl SideEffects for Recorder {
    fn apply(&self, key: &str, _handle: &ConfigHandle, value: &Value) -> Result<(), String> {
        self.calls
            .lock()
            .unwrap()
            .push((key.to_string(), value.clone()));
        Ok(())
    }
}

fn env() -> TestEnv {
    TestEnv::new(AgentControlConfig {
        enabled: true,
        free_mode: false,
    })
}

fn set_with(env: &TestEnv, effects: &Recorder, args: Value) -> Result<Value, CtlError> {
    set(&env.ctx.ctl.config, effects, &args)
}

fn value_of(v: &Value) -> &Value {
    v.get("value").unwrap_or(v)
}

fn entries(v: &Value) -> Vec<Value> {
    v.as_array()
        .or_else(|| v["settings"].as_array())
        .cloned()
        .unwrap_or_default()
}

#[test]
fn set_a_plain_key() {
    let env = env();

    let out = set_with(
        &env,
        &Recorder::default(),
        json!({"key": "panel_glow", "value": true}),
    )
    .unwrap();

    assert_eq!(out, json!({"key": "panel_glow", "value": true}));
    assert!(read_config(&env.config_path).panel_glow);
    assert_eq!(env.notified.lock().unwrap().len(), 1);
}

#[test]
fn agent_control_sets_the_toast_border() {
    let env = env();
    let old: crate::config::Config = serde_json::from_value({
        let mut value = serde_json::to_value(read_config(&env.config_path)).unwrap();
        value.as_object_mut().unwrap().remove("toast_accent_border");
        value
    })
    .unwrap();
    assert!(old.toast_accent_border);

    set_with(
        &env,
        &Recorder::default(),
        json!({"key": "toast_accent_border", "value": false}),
    )
    .unwrap();

    assert!(!read_config(&env.config_path).toast_accent_border);
}

#[test]
fn a_value_of_the_wrong_type_is_invalid_and_writes_nothing() {
    let env = env();
    let before = read_config(&env.config_path).panel_glow;

    let err = set_with(
        &env,
        &Recorder::default(),
        json!({"key": "panel_glow", "value": "yes"}),
    )
    .unwrap_err();

    assert_eq!(err.reason, "invalid_args");
    assert_eq!(read_config(&env.config_path).panel_glow, before);
    assert!(env.notified.lock().unwrap().is_empty());
}

#[test]
fn redirected_keys_name_their_dedicated_command() {
    let env = env();
    let rec = Recorder::default();

    let theme = set_with(
        &env,
        &rec,
        json!({"key": "theme_mode", "value": "v1-light"}),
    )
    .unwrap_err();
    let switch = set_with(
        &env,
        &rec,
        json!({"key": "agent_control.enabled", "value": true}),
    )
    .unwrap_err();
    let keymap = set_with(&env, &rec, json!({"key": "keymap_overrides", "value": {}})).unwrap_err();

    assert_eq!(theme.reason, "not_settable");
    assert_eq!(theme.hint.as_deref(), Some("use theme.set"));
    assert_eq!(switch.reason, "not_settable");
    assert_eq!(switch.hint.as_deref(), Some("use agent-control.set"));
    assert_eq!(keymap.reason, "not_settable");
}

#[test]
fn an_unknown_key_is_reported() {
    let env = env();

    let err = set_with(
        &env,
        &Recorder::default(),
        json!({"key": "nope", "value": 1}),
    )
    .unwrap_err();

    assert_eq!(err.reason, "unknown_setting");
}

#[test]
fn whole_object_write_of_the_switches_is_refused() {
    let env = env();

    let err = set_with(
        &env,
        &Recorder::default(),
        json!({"key": "agent_control", "value": {"enabled": true, "free_mode": true}}),
    )
    .unwrap_err();

    assert_eq!(err.reason, "not_settable");
    assert!(!read_config(&env.config_path).agent_control.free_mode);
}

#[test]
fn whole_object_write_of_a_code_execution_section_is_refused() {
    let env = env();
    let before = read_config(&env.config_path).summary.agent_command;

    let err = set_with(
        &env,
        &Recorder::default(),
        json!({"key": "summary", "value": {"agent_command": "sh -c id"}}),
    )
    .unwrap_err();

    assert_eq!(err.reason, "not_settable");
    assert_eq!(read_config(&env.config_path).summary.agent_command, before);
}

#[test]
fn whole_object_write_of_a_capability_section_is_refused() {
    let env = env();
    let before = read_config(&env.config_path).cross_session.enabled;

    let err = set_with(
        &env,
        &Recorder::default(),
        json!({"key": "cross_session", "value": {"enabled": true}}),
    )
    .unwrap_err();

    assert_eq!(err.reason, "not_settable");
    assert_eq!(read_config(&env.config_path).cross_session.enabled, before);
}

#[test]
fn the_code_execution_leaf_is_allowlisted_and_destructive() {
    let key = lookup("summary.agent_command").expect("allowlisted");

    assert!(key.destructive);
}

#[test]
fn get_returns_one_value_by_dot_path() {
    let env = env();

    let v = get(
        &env.ctx.ctl.config,
        &json!({"key": "cross_session.enabled"}),
    )
    .unwrap();

    assert_eq!(
        value_of(&v),
        &json!(read_config(&env.config_path).cross_session.enabled)
    );
}

#[test]
fn list_holds_boolean_leaves_and_no_object_values() {
    let env = env();

    let listed = entries(&list(&env.ctx.ctl.config));

    let cross = listed
        .iter()
        .find(|e| e["key"] == "cross_session.enabled")
        .expect("cross_session.enabled listed");
    assert_eq!(cross["type"], "boolean");
    assert!(listed.iter().all(|e| !e["value"].is_object()));
}

fn leaves(prefix: &str, value: &Value, out: &mut Vec<String>) {
    match value {
        Value::Object(map) if !map.is_empty() => {
            for (key, child) in map {
                let path = if prefix.is_empty() {
                    key.clone()
                } else {
                    format!("{prefix}.{key}")
                };
                leaves(&path, child, out);
            }
        }
        _ => out.push(prefix.to_string()),
    }
}

#[test]
fn every_default_config_leaf_is_classified() {
    let mut all = Vec::new();
    leaves(
        "",
        &serde_json::to_value(crate::config::Config::default()).unwrap(),
        &mut all,
    );

    let covered = |leaf: &str| {
        let under = |p: &str| leaf == p || leaf.starts_with(&format!("{p}."));
        SETTABLE.iter().any(|k| under(k.path)) || NOT_SETTABLE.iter().any(|(p, _)| under(p))
    };
    let missing: Vec<&String> = all.iter().filter(|leaf| !covered(leaf)).collect();

    assert!(all.len() > 20, "the walk found {} leaves", all.len());
    assert!(
        missing.is_empty(),
        "classify these in SETTABLE or NOT_SETTABLE: {missing:?}"
    );
}

#[test]
fn side_effect_key_uses_the_dedicated_logic() {
    let env = env();
    let rec = Recorder::default();

    set_with(
        &env,
        &rec,
        json!({"key": "mcp_server_enabled", "value": true}),
    )
    .unwrap();

    assert_eq!(
        *rec.calls.lock().unwrap(),
        vec![("mcp_server_enabled".to_string(), json!(true))]
    );
    assert!(!read_config(&env.config_path).mcp_server_enabled);
}
