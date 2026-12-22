use std::collections::HashSet;

use serde_json::Value;

use super::support::{
    ALWAYS, CROSSSESSION_READS, EXTRA_READS, FRONTEND_NAMES, LINEAR_READS, OTHER_READS, all_names,
};
use crate::config::AgentControlConfig;
use crate::ctl::commands::git_files_support::{FREE, caller};
use crate::ctl::fake_host::TestEnv;
use crate::ctl::registry::{CommandSpec, DestructiveRule, Executor, find, help_json, registry};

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

fn spec(name: &str) -> &'static CommandSpec {
    find(name).unwrap_or_else(|| panic!("{name} is registered"))
}

fn schema_keywords(schema: &Value, found: &mut Vec<String>) {
    let Value::Object(map) = schema else {
        return;
    };
    for (key, value) in map {
        found.push(key.clone());
        match key.as_str() {
            "properties" => {
                if let Value::Object(props) = value {
                    props.values().for_each(|prop| schema_keywords(prop, found));
                }
            }
            "items" => schema_keywords(value, found),
            _ => {}
        }
    }
}

#[test]
fn the_103_names_are_present_unique_and_match_the_pattern() {
    let pattern = regex::Regex::new(r"^[a-z][a-z0-9-]*(\.[a-z][a-z0-9-]*)*$").unwrap();
    let listed: Vec<String> = help_json(Some(AgentControlConfig::default()), true)["commands"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["name"].as_str().unwrap().to_string())
        .collect();

    let names = all_names();
    let unique: HashSet<_> = names.iter().collect();
    assert_eq!(names.len(), 103);
    assert_eq!(unique.len(), 103);
    for name in names {
        assert!(pattern.is_match(name), "{name}");
        assert_eq!(
            registry().iter().filter(|spec| spec.name == name).count(),
            1,
            "{name} must be registered exactly once"
        );
        assert!(spec(name).public, "{name}");
        assert!(listed.iter().any(|n| n == name), "{name} missing from help");
    }
}

#[test]
fn the_always_set_is_pinned() {
    let always: HashSet<&str> = all_names()
        .into_iter()
        .filter(|name| {
            matches!(
                find(name).map(|s| s.destructive),
                Some(DestructiveRule::Always)
            )
        })
        .collect();

    let expected: HashSet<&str> = ALWAYS.iter().copied().collect();
    assert_eq!(always, expected);
    assert_eq!(expected.len(), 15);
}

#[test]
fn the_depends_set_is_pinned() {
    for name in [
        "summary.set",
        "scratchpad.write",
        "summary.set-project-disabled",
        "linear.send-issue",
        "linear.spawn-worktree",
    ] {
        assert!(
            matches!(spec(name).destructive, DestructiveRule::Depends { .. }),
            "{name}"
        );
    }
}

#[test]
fn read_only_commands_are_never_destructive_and_flagged_read_only() {
    let reads = LINEAR_READS
        .iter()
        .chain(OTHER_READS.iter())
        .chain(CROSSSESSION_READS.iter())
        .chain(EXTRA_READS.iter());
    for name in reads {
        let row = spec(name);
        assert!(row.read_only, "{name}");
        assert!(matches!(row.destructive, DestructiveRule::Never), "{name}");
    }
}

#[test]
fn every_schema_uses_only_supported_keywords() {
    for name in all_names() {
        let mut found = Vec::new();
        schema_keywords(&(spec(name).args_schema)(), &mut found);
        for keyword in found {
            assert!(
                SUPPORTED_KEYWORDS.contains(&keyword.as_str()),
                "{name} uses the unsupported keyword `{keyword}`"
            );
        }
    }
}

#[test]
fn frontend_commands_json_equals_the_registry_frontend_rows() {
    let listed: Vec<String> = serde_json::from_str(include_str!(
        "../../../../../src/lib/ctl/frontend-commands.json"
    ))
    .unwrap();
    let from_json: HashSet<&str> = listed.iter().map(String::as_str).collect();
    // Backend rows whose executor finishes by calling the frontend handler of the same name.
    let forwarded = ["session.open", "session.close"];
    let from_registry: HashSet<&str> = registry()
        .iter()
        .filter(|spec| spec.executor == Executor::Frontend)
        .map(|spec| spec.name)
        .chain(forwarded)
        .collect();

    assert_eq!(from_json, from_registry);
    for name in FRONTEND_NAMES.iter().chain(["scratchpad.editors"].iter()) {
        assert!(from_registry.contains(name), "{name} is not a frontend row");
        assert!(
            from_json.contains(name),
            "{name} is not in frontend-commands.json"
        );
    }
}

#[test]
fn scratchpad_editors_is_an_internal_frontend_row() {
    let row = spec("scratchpad.editors");

    assert!(!row.public);
    assert_eq!(row.executor, Executor::Frontend);
    let listed = help_json(None, false)["commands"].to_string();
    assert!(!listed.contains("scratchpad.editors"));
}

#[tokio::test]
async fn dispatch_returns_none_for_a_foundation_name() {
    let env = TestEnv::new(FREE);

    let done = super::dispatch(
        "settings.get",
        &env.ctx,
        &caller("S1"),
        &serde_json::json!({}),
        None,
        false,
    )
    .await;

    assert!(done.is_none());
}

#[tokio::test]
async fn dispatch_answers_the_names_of_its_own_slice() {
    let env = TestEnv::new(FREE);

    let done = super::dispatch(
        "session.cost",
        &env.ctx,
        &caller("S1"),
        &serde_json::json!({"session_id": "missing"}),
        None,
        false,
    )
    .await;

    let error = done.expect("the slice owns session.cost").unwrap_err();
    assert_eq!(error.reason, "unknown_session");
}
