use super::*;
use serde_json::json;
use std::collections::HashSet;

const PUBLIC_NAMES: [&str; 57] = [
    "help",
    "agent-control.status",
    "agent-control.set",
    "settings.list",
    "settings.get",
    "settings.set",
    "theme.list",
    "theme.set",
    "workspace.list",
    "session.list",
    "session.create-worktree",
    "session.open",
    "session.close",
    "activity.list",
    "workspace.get",
    "workspace.create",
    "workspace.delete",
    "workspace.reorder",
    "workspace.set-openspec-dir",
    "workspace.set-plans-dir",
    "workspace.set-env-shells",
    "workspace.init-git",
    "session.create",
    "session.rename",
    "session.delete",
    "session.send",
    "session.resume",
    "session.set-env-shells",
    "session.search-output",
    "worktree.list",
    "worktree.approve",
    "worktree.deny",
    "layout.get",
    "layout.set",
    "pane.split",
    "pane.close",
    "pane.close-shell",
    "pane.focus",
    "pane.open-shell",
    "panel.open",
    "panel.close",
    "tab.list",
    "tab.open",
    "tab.reopen",
    "tab.focus",
    "tab.close",
    "quake.set",
    "quake.shell-new",
    "quake.shell-focus",
    "quake.shell-close",
    "zen.set",
    "settings.open",
    "settings.close",
    "palette.set",
    "ui.actions",
    "ui.action",
    "browser.access-set",
];

const SUPPORTED_KEYWORDS: [&str; 11] = [
    "type",
    "enum",
    "required",
    "properties",
    "additionalProperties",
    "minimum",
    "maximum",
    "maxLength",
    "items",
    "description",
    "default",
];

fn command_names(help: &Value) -> Vec<String> {
    help["commands"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["name"].as_str().unwrap().to_string())
        .collect()
}

fn unsupported_keywords(schema: &Value, path: &str, found: &mut Vec<String>) {
    let Some(object) = schema.as_object() else {
        return;
    };
    for (keyword, value) in object {
        if !SUPPORTED_KEYWORDS.contains(&keyword.as_str()) {
            found.push(format!("{path}/{keyword}"));
        }
        match keyword.as_str() {
            "properties" => {
                for (name, child) in value.as_object().into_iter().flatten() {
                    unsupported_keywords(child, &format!("{path}/properties/{name}"), found);
                }
            }
            "items" => unsupported_keywords(value, &format!("{path}/items"), found),
            _ => {}
        }
    }
}

#[test]
fn help_lists_the_first_command_set() {
    let help = help_json(Some(AgentControlConfig::default()), true);

    let names: HashSet<String> = command_names(&help).into_iter().collect();
    let missing: Vec<&str> = PUBLIC_NAMES
        .iter()
        .copied()
        .filter(|name| !names.contains(*name))
        .collect();
    assert!(
        missing.is_empty(),
        "help lost foundation commands: {missing:?}"
    );
}

#[test]
fn internal_commands_exist_in_the_registry_but_not_in_help() {
    let help = help_json(None, false);

    let listed = command_names(&help);
    for internal in ["session.activate-new", "session.tabs"] {
        let spec = find(internal).unwrap_or_else(|| panic!("{internal} is registered"));
        assert!(!spec.public);
        assert_eq!(spec.executor, Executor::Frontend);
        assert!(!listed.iter().any(|name| name == internal));
    }
}

#[test]
fn every_name_matches_the_pattern_and_is_unique() {
    let pattern = regex::Regex::new(r"^[a-z][a-z0-9-]*(\.[a-z][a-z0-9-]*)*$").unwrap();
    assert!(registry().len() >= PUBLIC_NAMES.len());

    let mut seen = HashSet::new();
    for spec in registry() {
        assert!(pattern.is_match(spec.name), "bad name {}", spec.name);
        assert!(seen.insert(spec.name), "duplicate name {}", spec.name);
    }
}

#[test]
fn every_schema_uses_only_supported_keywords() {
    assert!(registry().len() >= PUBLIC_NAMES.len());

    let mut found = Vec::new();
    for spec in registry() {
        unsupported_keywords(&(spec.args_schema)(), spec.name, &mut found);
    }

    assert!(found.is_empty(), "unsupported keywords: {found:?}");
}

#[test]
fn help_without_the_app_has_no_switch_state() {
    let help = help_json(None, false);

    assert_eq!(help["app_running"], json!(false));
    assert_eq!(help["agent_control"], Value::Null);
}

#[test]
fn help_with_the_app_reports_the_stored_switches() {
    let help = help_json(
        Some(AgentControlConfig {
            enabled: true,
            free_mode: false,
        }),
        true,
    );

    assert_eq!(help["app_running"], json!(true));
    assert_eq!(
        help["agent_control"],
        json!({ "enabled": true, "free_mode": false })
    );
}

#[test]
fn read_only_flags_follow_the_command_set() {
    assert!(find("session.list").unwrap().read_only);
    assert!(!find("theme.set").unwrap().read_only);
    assert!(!find("session.create-worktree").unwrap().read_only);
}

#[test]
fn browser_access_set_is_a_public_backend_command_decided_by_its_precheck() {
    let spec = find("browser.access-set").expect("registered");

    assert!(spec.public);
    assert!(!spec.read_only);
    assert_eq!(spec.executor, Executor::Backend);
    assert_eq!(spec.precheck, Some(Precheck::BrowserAccess));
    let schema = (spec.args_schema)();
    assert_eq!(schema["additionalProperties"], json!(false));
    assert_eq!(schema["required"], json!(["enabled"]));
    assert_eq!(schema["properties"]["enabled"]["type"], "boolean");
    assert_eq!(schema["properties"]["session_id"]["type"], "string");
}
