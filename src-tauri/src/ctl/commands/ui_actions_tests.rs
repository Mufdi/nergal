use super::{ACTIONS, ActionClass, ActionRule};
use crate::ctl::fake_host::ConfirmStep;
use crate::ctl::host::ConfirmOutcome;
use crate::ctl::sessions_layout_support::*;
use serde_json::{Value, json};

fn shortcut_ids() -> Vec<String> {
    let re = regex::Regex::new(r#"id: "([a-z0-9-]+)""#).unwrap();
    re.captures_iter(include_str!("../../../../src/stores/shortcuts.ts"))
        .map(|c| c[1].to_string())
        .collect()
}

fn row(id: &str) -> Option<&'static super::ActionRow> {
    ACTIONS.iter().find(|r| r.id == id)
}

fn world(control: crate::config::AgentControlConfig) -> SlEnv {
    let sl = SlEnv::new(control);
    sl.git_workspace("W1");
    sl.session("S1", "W1", "caller");
    sl
}

async fn act(sl: &SlEnv, args: Value) -> Value {
    sl.run(&session_caller("S1"), "ui.action", args).await
}

#[test]
fn new_shortcut_without_a_row() {
    for id in shortcut_ids() {
        let rows = ACTIONS.iter().filter(|r| r.id == id).count();
        assert_eq!(
            rows, 1,
            "shortcut `{id}` has {rows} rows in the classification table. Fix: add a row to ctl/commands/ui_actions.rs and an entry to ctl/coverage.rs"
        );
    }
}

#[test]
fn removed_shortcut_leaves_a_row() {
    let ids = shortcut_ids();
    for r in ACTIONS {
        assert!(
            ids.contains(&r.id.to_string()),
            "row `{}` has no shortcut in src/stores/shortcuts.ts. Fix: remove the row from ctl/commands/ui_actions.rs and its entry from ctl/coverage.rs",
            r.id
        );
    }
    assert_eq!(ACTIONS.len(), ids.len());
}

#[test]
fn classification_table_is_complete() {
    let ids = shortcut_ids();

    for id in &ids {
        assert_eq!(
            ACTIONS.iter().filter(|r| r.id == id.as_str()).count(),
            1,
            "{id}"
        );
    }
    for r in ACTIONS {
        assert!(ids.iter().any(|id| id == r.id), "{}", r.id);
    }
}

#[tokio::test]
async fn palette_action_points_to_its_command() {
    let sl = world(FREE);

    let out = act(&sl, json!({"id": "command-palette"})).await;

    assert_eq!(reason(&out), "not_agent_facing", "{out}");
    assert!(
        out["error"]["hint"]
            .as_str()
            .unwrap()
            .contains("palette.set")
    );
}

#[test]
fn palette_only_action_is_classified_too() {
    assert!(
        shortcut_ids().contains(&"provider-status-claude".to_string()),
        "the action has no key and lives only in the palette"
    );

    let r = row("provider-status-claude").expect("a key-less action has a row");

    assert_ne!(r.class, ActionClass::Excluded);
    assert_eq!(r.rule, ActionRule::Never);
}

#[test]
fn the_destructive_actions_of_the_table_are_exactly_the_documented_ones() {
    for id in [
        "close-session",
        "close-pane",
        "save-file",
        "revise-or-resolve",
        "ship-session",
        "push-session",
        "complete-merge",
        "clear-completed-tasks",
    ] {
        assert_eq!(row(id).map(|r| r.rule), Some(ActionRule::Always), "{id}");
    }
    assert!(matches!(
        row("close-tab").map(|r| r.rule),
        Some(ActionRule::Depends(_))
    ));
    for r in ACTIONS {
        let expected_always = [
            "close-session",
            "close-pane",
            "save-file",
            "revise-or-resolve",
            "ship-session",
            "push-session",
            "complete-merge",
            "clear-completed-tasks",
        ]
        .contains(&r.id);
        if !expected_always && r.id != "close-tab" {
            assert_eq!(r.rule, ActionRule::Never, "{}", r.id);
        }
    }
}

#[test]
fn the_excluded_actions_are_the_documented_ones_and_session_slots_use_session_open() {
    for id in [
        "leader",
        "focus-left",
        "focus-right",
        "focus-terminal",
        "focus-panel",
        "nav-up",
        "nav-down",
        "terminal-find",
        "browser-focus-url",
        "open-agent-activity",
        "command-palette",
    ] {
        assert_eq!(
            row(id).map(|r| r.class),
            Some(ActionClass::Excluded),
            "{id}"
        );
    }
    for slot in 1..=9 {
        let id = format!("session-{slot}");
        let r = row(&id).unwrap_or_else(|| panic!("{id} has no row"));
        assert_eq!(r.class, ActionClass::Excluded, "{id}");
        assert_eq!(r.replaced_by, Some("session.open"), "{id}");
    }
    assert_eq!(
        row("command-palette").unwrap().replaced_by,
        Some("palette.set")
    );
}

#[tokio::test]
async fn running_an_action_by_id_calls_the_window_and_returns_ran() {
    let sl = world(ON);
    sl.fake().script_frontend(
        "ui.action",
        vec![Ok(json!({"id": "open-git", "ran": true, "effect": true}))],
    );

    let out = act(&sl, json!({"id": "open-git"})).await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(out["result"]["id"], "open-git");
    assert_eq!(out["result"]["ran"], true);
    assert!(sl.fake().confirm_prompts().is_empty());
}

#[tokio::test]
async fn ship_asks_with_free_mode_off_and_runs_without_a_dialog_in_free_mode() {
    let asked = world(ON);
    asked
        .fake()
        .script_confirm(ConfirmStep::Outcome(ConfirmOutcome::Deny));
    asked
        .fake()
        .script_frontend("ui.action", vec![Ok(json!({}))]);
    let free = world(FREE);
    for sl in [&asked, &free] {
        sl.fake()
            .script_frontend("layout.get", vec![Ok(json!({"active_session_id": "S1"}))]);
    }
    free.fake()
        .script_frontend("ui.action", vec![Ok(json!({"ran": true}))]);

    let denied = act(&asked, json!({"id": "ship-session"})).await;
    let allowed = act(&free, json!({"id": "ship-session"})).await;

    assert_eq!(reason(&denied), "confirmation_denied", "{denied}");
    assert!(asked.fake().calls_to("ui.action").is_empty());
    assert_eq!(allowed["ok"], true, "{allowed}");
    assert!(free.fake().confirm_prompts().is_empty());
}

#[tokio::test]
async fn closing_a_session_tab_asks_unless_the_zone_is_the_panel() {
    let sl = world(ON);
    sl.fake()
        .script_frontend("layout.get", vec![Ok(json!({"active_session_id": "S1"}))]);
    sl.fake()
        .script_confirm(ConfirmStep::Outcome(ConfirmOutcome::Deny));
    sl.fake()
        .script_frontend("ui.action", vec![Ok(json!({"ran": true}))]);

    let session_tab = act(&sl, json!({"id": "close-tab"})).await;
    let panel_tab = act(&sl, json!({"id": "close-tab", "zone": "panel"})).await;

    assert_eq!(reason(&session_tab), "confirmation_denied", "{session_tab}");
    assert_eq!(panel_tab["ok"], true, "{panel_tab}");
    assert_eq!(sl.fake().confirm_prompts().len(), 1);
}

#[tokio::test]
async fn excluded_frozen_and_unknown_ids_are_refused_in_the_backend() {
    let sl = world(FREE);

    let excluded = act(&sl, json!({"id": "nav-down"})).await;
    let palette = act(&sl, json!({"id": "command-palette"})).await;
    let slot = act(&sl, json!({"id": "session-3"})).await;
    let frozen = act(&sl, json!({"id": "open-clickup"})).await;
    let unknown = act(&sl, json!({"id": "teleport"})).await;

    assert_eq!(reason(&excluded), "not_agent_facing", "{excluded}");
    assert_eq!(reason(&palette), "not_agent_facing", "{palette}");
    assert!(
        palette["error"]["hint"]
            .as_str()
            .unwrap()
            .contains("palette.set")
    );
    assert!(
        slot["error"]["hint"]
            .as_str()
            .unwrap()
            .contains("session.open")
    );
    assert_eq!(reason(&frozen), "frozen", "{frozen}");
    assert_eq!(reason(&unknown), "unknown_action", "{unknown}");
    assert!(sl.fake().calls_to("ui.action").is_empty());
}

#[tokio::test]
async fn frozen_action() {
    let sl = world(FREE);

    let out = act(&sl, json!({"id": "open-clickup"})).await;

    assert_eq!(reason(&out), "frozen", "{out}");
    assert!(sl.fake().calls_to("ui.action").is_empty());
}

#[tokio::test]
async fn an_invalid_zone_or_a_missing_id_is_invalid_args() {
    let sl = world(FREE);

    let zone = act(&sl, json!({"id": "next-tab", "zone": "basement"})).await;
    let missing = act(&sl, json!({})).await;

    assert_eq!(reason(&zone), "invalid_args", "{zone}");
    assert_eq!(reason(&missing), "invalid_args", "{missing}");
}

#[tokio::test]
async fn the_window_refusal_for_another_session_comes_back_as_not_active() {
    let sl = world(FREE);
    sl.fake().script_frontend(
        "ui.action",
        vec![Err(crate::ctl::CtlError::new(
            "not_active",
            "session B is not active",
        )
        .with_hint("run `session.open` first"))],
    );

    let out = act(&sl, json!({"id": "open-diff", "session_id": "B"})).await;

    assert_eq!(reason(&out), "not_active", "{out}");
    assert!(
        out["error"]["hint"]
            .as_str()
            .unwrap()
            .contains("session.open")
    );
}

#[tokio::test]
async fn the_zone_and_session_are_forwarded_to_the_window_handler() {
    let sl = world(FREE);
    sl.fake()
        .script_frontend("ui.action", vec![Ok(json!({"ran": true}))]);

    act(
        &sl,
        json!({"id": "next-tab", "zone": "panel", "session_id": "S1"}),
    )
    .await;

    let sent = &sl.fake().calls_to("ui.action")[0].args;
    assert_eq!(sent["id"], "next-tab");
    assert_eq!(sent["zone"], "panel");
    assert_eq!(sent["session_id"], "S1");
}

#[tokio::test]
async fn listing_returns_one_entry_per_shortcut_with_its_rule() {
    let sl = world(ON);

    let out = sl.run(&external(), "ui.actions", json!({})).await;

    assert_eq!(out["ok"], true, "{out}");
    let entries = out["result"].as_array().unwrap();
    assert_eq!(entries.len(), shortcut_ids().len());
    let push = entries.iter().find(|e| e["id"] == "push-session").unwrap();
    assert_eq!(push["destructive"], "always");
    for field in ["id", "label", "class", "destructive"] {
        assert!(entries[0].get(field).is_some(), "missing {field}");
    }
    let excluded = entries.iter().find(|e| e["id"] == "nav-down").unwrap();
    assert!(excluded.get("reason").is_some() || excluded.get("replaced_by").is_some());
}

#[tokio::test]
async fn an_agent_cannot_start_a_translation() {
    for (mode, control) in [("free mode off", ON), ("free mode on", FREE)] {
        let sl = world(control);

        let out = act(&sl, json!({"id": "toggle-translation"})).await;

        assert_eq!(reason(&out), "not_agent_facing", "{mode}: {out}");
        assert!(sl.fake().confirm_prompts().is_empty(), "{mode}");
        assert!(sl.fake().calls_to("ui.action").is_empty(), "{mode}");
    }
}
