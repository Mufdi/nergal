use serde_json::{Value, json};

use super::git_files_support::{FREE, Gf, ON, caller, reason};
use super::settable::{NOT_SETTABLE, SETTABLE, SettableKind, lookup};
use crate::config::{AgentControlConfig, Config, SummaryBackend};
use crate::ctl::fake_host::{read_config, write_config};
use crate::ctl::registry::find;

async fn set(gf: &Gf, key: &str, value: Value) -> Value {
    gf.run(
        &caller("S1"),
        "settings.set",
        json!({"key": key, "value": value}),
    )
    .await
}

fn gf_with(control: AgentControlConfig, change: impl FnOnce(&mut Config)) -> Gf {
    let gf = Gf::new(control);
    let mut cfg = read_config(&gf.env.config_path);
    change(&mut cfg);
    write_config(&gf.env.config_path, &cfg);
    gf
}

#[tokio::test]
async fn soft_worktree_cap_of_zero_is_valid_and_201_is_refused() {
    let gf = Gf::new(FREE);

    let zero = set(&gf, "agent_spawned_worktrees.soft_worktree_cap", json!(0)).await;
    let over = set(&gf, "agent_spawned_worktrees.soft_worktree_cap", json!(201)).await;

    assert_eq!(zero["ok"], true, "{zero}");
    assert_eq!(reason(&over), "invalid_args", "{over}");
    assert_eq!(
        read_config(&gf.env.config_path)
            .agent_spawned_worktrees
            .soft_worktree_cap,
        0
    );
}

#[tokio::test]
async fn a_request_timeout_below_the_clamp_is_refused() {
    let gf = Gf::new(FREE);
    let before = read_config(&gf.env.config_path)
        .agent_spawned_worktrees
        .request_timeout_secs;

    let out = set(
        &gf,
        "agent_spawned_worktrees.request_timeout_secs",
        json!(5),
    )
    .await;

    assert_eq!(reason(&out), "invalid_args", "{out}");
    assert_eq!(
        read_config(&gf.env.config_path)
            .agent_spawned_worktrees
            .request_timeout_secs,
        before
    );
}

#[tokio::test]
async fn an_integer_out_of_range_is_refused_and_writes_nothing() {
    let gf = Gf::new(FREE);
    let before = read_config(&gf.env.config_path).cross_session.max_hops;

    let out = set(&gf, "cross_session.max_hops", json!(500)).await;

    assert_eq!(reason(&out), "invalid_args", "{out}");
    assert_eq!(
        read_config(&gf.env.config_path).cross_session.max_hops,
        before
    );
}

#[tokio::test]
async fn an_enum_outside_its_options_is_refused() {
    let gf = Gf::new(FREE);
    let before = read_config(&gf.env.config_path).keyboard_ownership;

    let out = set(&gf, "keyboard_ownership", json!("both")).await;
    let valid = set(&gf, "keyboard_ownership", json!("agent")).await;

    assert_eq!(reason(&out), "invalid_args", "{out}");
    assert_ne!(before, "both");
    assert_eq!(valid["ok"], true, "{valid}");
    assert_eq!(read_config(&gf.env.config_path).keyboard_ownership, "agent");
}

#[tokio::test]
async fn a_formerly_blocked_tuning_key_is_settable() {
    let gf = Gf::new(FREE);

    let out = set(&gf, "summary.history_window_days", json!(14)).await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(
        read_config(&gf.env.config_path).summary.history_window_days,
        14
    );
}

#[tokio::test]
async fn raising_a_spawn_limit_asks_before_writing() {
    let gf = Gf::new(ON);
    gf.deny();
    let before = read_config(&gf.env.config_path)
        .agent_spawned_worktrees
        .max_pending_per_session;

    let out = set(
        &gf,
        "agent_spawned_worktrees.max_pending_per_session",
        json!(20),
    )
    .await;

    assert_eq!(gf.prompts(), 1, "{out}");
    assert_eq!(reason(&out), "confirmation_denied", "{out}");
    assert_eq!(
        read_config(&gf.env.config_path)
            .agent_spawned_worktrees
            .max_pending_per_session,
        before
    );
}

#[tokio::test]
async fn turning_the_summary_backend_off_does_not_ask() {
    let gf = gf_with(ON, |cfg| cfg.summary.backend = SummaryBackend::AgentCli);

    let out = set(&gf, "summary.backend", json!("off")).await;

    assert_eq!(gf.prompts(), 0, "{out}");
    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(
        read_config(&gf.env.config_path).summary.backend,
        SummaryBackend::Off
    );
}

#[tokio::test]
async fn turning_the_summary_backend_on_asks() {
    let gf = gf_with(ON, |cfg| cfg.summary.backend = SummaryBackend::Off);
    gf.deny();

    let out = set(&gf, "summary.backend", json!("api_key")).await;

    assert_eq!(gf.prompts(), 1, "{out}");
    assert_eq!(
        read_config(&gf.env.config_path).summary.backend,
        SummaryBackend::Off
    );
}

#[tokio::test]
async fn keymap_is_redirected_to_its_command() {
    let gf = Gf::new(FREE);
    let before = read_config(&gf.env.config_path).keymap_overrides;

    let out = set(&gf, "keymap_overrides", json!({"open-git": "ctrl+alt+y"})).await;

    assert_eq!(reason(&out), "not_settable", "{out}");
    assert_eq!(out["error"]["hint"], "use keymap.set", "{out}");
    assert_eq!(read_config(&gf.env.config_path).keymap_overrides, before);
}

#[tokio::test]
async fn unknown_agent_id() {
    let gf = Gf::new(FREE);
    let before = read_config(&gf.env.config_path).default_agent;

    let out = set(&gf, "default_agent", json!("nope")).await;

    assert_eq!(reason(&out), "invalid_args", "{out}");
    assert_eq!(read_config(&gf.env.config_path).default_agent, before);
}

#[tokio::test]
async fn a_nullable_key_leaves_value_untyped_and_the_executor_checks_it() {
    let gf = Gf::new(FREE);
    let schema = (find("settings.set").unwrap().args_schema)();
    assert!(schema["properties"]["value"].get("type").is_none());

    let text = set(&gf, "linear_poll_interval_secs", json!("soon")).await;
    let low = set(&gf, "linear_poll_interval_secs", json!(5)).await;
    let ok = set(&gf, "linear_poll_interval_secs", json!(60)).await;
    let cleared = set(&gf, "linear_poll_interval_secs", Value::Null).await;

    assert_eq!(reason(&text), "invalid_args", "{text}");
    assert_eq!(reason(&low), "invalid_args", "{low}");
    assert_eq!(ok["ok"], true, "{ok}");
    assert_eq!(cleared["ok"], true, "{cleared}");
    assert_eq!(
        read_config(&gf.env.config_path).linear_poll_interval_secs,
        None
    );
}

#[test]
fn the_new_keys_carry_the_bounds_of_the_design() {
    let ranges = [
        ("linear_poll_interval_secs", (10, 86_400)),
        ("linear_active_window_days", (0, 3_650)),
        ("summary.history_window_days", (0, 365)),
        ("cross_session.max_hops", (1, 20)),
        ("cross_session.deadline_secs", (60, 604_800)),
        ("agent_spawned_worktrees.max_pending_per_session", (1, 50)),
        ("agent_spawned_worktrees.request_timeout_secs", (60, 86_400)),
        ("agent_spawned_worktrees.soft_worktree_cap", (0, 200)),
    ];
    for (path, range) in ranges {
        let key = lookup(path).unwrap_or_else(|| panic!("{path} is settable"));
        assert_eq!(key.range, Some(range), "{path}");
    }
    for path in [
        "linear_hidden_states",
        "linear_collapsed_groups",
        "summary.api_model",
    ] {
        assert!(lookup(path).is_some(), "{path}");
    }
    assert!(matches!(
        lookup("linear_poll_interval_secs").unwrap().kind,
        SettableKind::IntOrNull
    ));
    assert_eq!(lookup("summary.backend").unwrap().safe_values, ["off"]);
    assert!(matches!(
        lookup("keyboard_ownership").unwrap().kind,
        SettableKind::Enum(["nergal", "agent"])
    ));
}

fn named_commands(hint: &str) -> Vec<String> {
    hint.trim_start_matches("use ")
        .split([',', ' '])
        .filter(|part| !part.is_empty() && *part != "or")
        .map(str::to_string)
        .collect()
}

#[test]
fn every_not_settable_hint_names_a_real_command_and_has_a_reason() {
    for (path, hint) in NOT_SETTABLE {
        assert!(!hint.trim().is_empty(), "{path} has no reason");
        if hint.starts_with("use ") {
            for command in named_commands(hint) {
                assert!(
                    find(&command).is_some(),
                    "the hint of {path} names `{command}`, which is not a command"
                );
            }
        }
    }
}

#[test]
fn the_redirect_hints_name_the_commands_of_this_change() {
    let hint = |path: &str| {
        NOT_SETTABLE
            .iter()
            .find(|(blocked, _)| *blocked == path)
            .map(|(_, hint)| *hint)
    };

    assert_eq!(hint("keymap_overrides"), Some("use keymap.set"));
    assert_eq!(hint("agent_overrides"), Some("use agent.override-set"));
    assert_eq!(
        hint("summary.disabled_projects"),
        Some("use summary.set-project-disabled")
    );
    assert_eq!(
        hint("custom_themes"),
        Some("use theme.custom-create, theme.custom-update or theme.custom-delete")
    );
    assert_eq!(
        hint("clickup_poll_interval_secs"),
        Some("ClickUp is frozen")
    );
    assert_eq!(hint("clickup_default_view"), Some("ClickUp is frozen"));
}

#[test]
fn the_tuning_keys_left_the_not_settable_list() {
    for path in [
        "linear_poll_interval_secs",
        "linear_active_window_days",
        "linear_hidden_states",
        "linear_collapsed_groups",
        "summary.backend",
        "summary.api_model",
        "summary.history_window_days",
        "cross_session.deadline_secs",
        "cross_session.max_hops",
        "agent_spawned_worktrees.max_pending_per_session",
        "agent_spawned_worktrees.request_timeout_secs",
    ] {
        assert!(
            NOT_SETTABLE.iter().all(|(blocked, _)| *blocked != path),
            "{path} is still not settable"
        );
    }
}

#[test]
fn every_settable_path_exists_in_the_default_config() {
    let defaults = serde_json::to_value(Config::default()).unwrap();
    for key in SETTABLE {
        let found = key
            .path
            .split('.')
            .try_fold(&defaults, |node, part| node.get(part));
        assert!(found.is_some(), "{} is not a config path", key.path);
    }
}

#[tokio::test]
async fn default_agent_is_validated() {
    let gf = Gf::new(ON);
    let before = read_config(&gf.env.config_path).default_agent;

    let out = set(&gf, "default_agent", json!("nope")).await;

    assert_eq!(reason(&out), "invalid_args", "{out}");
    assert_eq!(gf.prompts(), 0);
    assert_eq!(read_config(&gf.env.config_path).default_agent, before);
}

fn default_leaf_paths(prefix: &str, value: &Value, out: &mut Vec<String>) {
    match value {
        Value::Object(map) if !map.is_empty() => {
            for (key, child) in map {
                let path = if prefix.is_empty() {
                    key.clone()
                } else {
                    format!("{prefix}.{key}")
                };
                default_leaf_paths(&path, child, out);
            }
        }
        _ => out.push(prefix.to_string()),
    }
}

#[test]
fn every_default_leaf_is_classified() {
    let defaults = serde_json::to_value(Config::default()).unwrap();
    let mut leaves = Vec::new();
    default_leaf_paths("", &defaults, &mut leaves);

    for leaf in &leaves {
        let settable = SETTABLE.iter().any(|key| {
            key.path == leaf
                || leaf
                    .strip_prefix(key.path)
                    .is_some_and(|rest| rest.starts_with('.'))
        });
        let refused = NOT_SETTABLE.iter().any(|(blocked, reason)| {
            !reason.trim().is_empty()
                && (leaf == blocked
                    || leaf
                        .strip_prefix(blocked)
                        .is_some_and(|rest| rest.starts_with('.')))
        });
        assert!(
            settable || refused,
            "{leaf} is neither settable nor on the not-settable list"
        );
    }
    assert!(leaves.len() > 20);
}
