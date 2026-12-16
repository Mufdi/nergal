use serde_json::{Value, json};

use super::linear_support::{
    KEY, ORG, active_org, linear_world, seed_active_workspace, workspace_ids,
};
use super::support::Ig;
use crate::config::AgentControlConfig;
use crate::ctl::commands::git_files_support::{FREE, ON, caller, reason};
use crate::linear::{auth, mirror};

fn world(control: AgentControlConfig) -> Ig {
    let ig = linear_world(control);
    ig.fake.linear.script_organization(ORG, "Example");
    ig
}

async fn add(ig: &Ig) -> Value {
    ig.run(
        &caller("S1"),
        "linear.add-workspace",
        json!({"api_key": KEY}),
    )
    .await
}

async fn run(ig: &Ig, command: &str, args: Value) -> Value {
    ig.run(&caller("S1"), command, args).await
}

fn stored_key(ig: &Ig, org: &str) -> Option<String> {
    ig.fake.secrets.named(&auth::account_for(org))
}

fn selected_teams(ig: &Ig) -> Vec<String> {
    ig.gf
        .env
        .ctx
        .with_db(|db| mirror::get_sync_state(db.conn()))
        .unwrap()
        .selected_team_ids
}

#[tokio::test]
async fn add_a_workspace() {
    let ig = world(ON);
    ig.gf.allow();

    let out = add(&ig).await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(ig.gf.prompts(), 1, "the add asks once");
    assert_eq!(stored_key(&ig, ORG).as_deref(), Some(KEY));
    assert_eq!(workspace_ids(&ig), vec![ORG.to_string()]);
    assert_eq!(active_org(&ig).as_deref(), Some(ORG));
    assert!(out["result"].to_string().contains(ORG), "{out}");
    assert_eq!(out["result"]["key_on_disk"], false, "{out}");
    assert_eq!(
        ig.fake.linear.restart_count(),
        1,
        "the new active workspace starts syncing"
    );
}

#[tokio::test]
async fn a_denied_add_stores_and_records_nothing() {
    let ig = world(ON);
    ig.gf.deny();

    let out = add(&ig).await;

    assert_eq!(reason(&out), "confirmation_denied", "{out}");
    assert!(ig.fake.secrets.store.lock().unwrap().is_empty());
    assert!(workspace_ids(&ig).is_empty());
}

#[tokio::test]
async fn a_plaintext_fallback_is_reported() {
    let ig = world(FREE);
    ig.fake.secrets.use_plaintext_fallback();

    let out = add(&ig).await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(out["result"]["key_on_disk"], true, "{out}");
    let warning = out["result"]["warning"].as_str().unwrap_or_default();
    assert!(
        warning.to_lowercase().contains("file"),
        "the warning must name the fallback file: {out}"
    );
}

#[tokio::test]
async fn status_reports_the_fallback_of_the_active_workspace() {
    let ig = world(ON);
    seed_active_workspace(&ig, ORG);
    ig.fake.secrets.use_plaintext_fallback();

    let out = run(&ig, "linear.status", json!({})).await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(out["result"]["key_on_disk"], true, "{out}");
    assert!(out["result"]["warning"].is_string(), "{out}");
    assert_eq!(out["result"]["active_workspace_id"], ORG, "{out}");
    assert!(!out.to_string().contains(KEY));
}

#[tokio::test]
async fn the_key_is_not_in_the_dialog_the_log_or_the_result() {
    let ig = world(ON);
    ig.gf.allow();

    let out = add(&ig).await;
    let activity = run(&ig, "activity.list", json!({})).await;
    let status = run(&ig, "linear.status", json!({})).await;

    assert_eq!(out["ok"], true, "{out}");
    let prompts = ig.gf.host().confirm_prompts();
    assert_eq!(prompts.len(), 1);
    assert_eq!(prompts[0].command, "linear.add-workspace");
    assert!(
        prompts[0].args_pretty.contains("***"),
        "the payload masks the key: {}",
        prompts[0].args_pretty
    );
    let payload = serde_json::to_string(&prompts[0]).unwrap();
    assert!(!payload.contains(KEY), "the dialog shows the key");
    let rows = serde_json::to_string(&ig.gf.env.rows()).unwrap();
    assert!(!rows.contains(KEY), "the activity log holds the key");
    assert!(
        rows.contains(r#"\"api_key\":\"***\""#),
        "args_summary masks the key: {rows}"
    );
    for (name, output) in [
        ("add result", &out),
        ("activity.list", &activity),
        ("linear.status", &status),
    ] {
        assert!(!output.to_string().contains(KEY), "{name} leaked the key");
    }
}

#[tokio::test]
async fn the_legacy_key_commands_are_not_commands() {
    let ig = world(FREE);

    for command in ["linear.set-key", "linear.clear-key"] {
        let out = run(&ig, command, json!({"api_key": "x"})).await;

        assert_eq!(reason(&out), "unknown_command", "{command}: {out}");
    }
}

#[tokio::test]
async fn validate_with_no_key() {
    let ig = world(ON);

    let out = run(&ig, "linear.validate-key", json!({})).await;

    assert_eq!(reason(&out), "no_linear_key", "{out}");
}

#[tokio::test]
async fn validate_with_a_workspace_that_has_no_stored_key() {
    let ig = world(ON);
    seed_active_workspace(&ig, ORG);
    ig.fake.secrets.store.lock().unwrap().clear();
    ig.fake.linear.script_viewer("u1", "Ana", "ana@example.com");

    let out = run(&ig, "linear.validate-key", json!({})).await;

    assert_eq!(reason(&out), "no_linear_key", "{out}");
}

#[tokio::test]
async fn validate_returns_no_email() {
    let ig = world(ON);
    seed_active_workspace(&ig, ORG);
    ig.fake.linear.script_viewer("u1", "Ana", "ana@example.com");

    let out = run(&ig, "linear.validate-key", json!({})).await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(out["result"]["id"], "u1", "{out}");
    assert_eq!(out["result"]["name"], "Ana", "{out}");
    assert!(!out.to_string().contains("ana@example.com"), "{out}");
    assert_eq!(ig.gf.prompts(), 0);
}

#[tokio::test]
async fn removing_a_workspace_asks() {
    let ig = world(ON);
    seed_active_workspace(&ig, ORG);
    ig.gf.deny();

    let denied = run(&ig, "linear.remove-workspace", json!({"org_id": ORG})).await;

    assert_eq!(reason(&denied), "confirmation_denied", "{denied}");
    let prompts = ig.gf.host().confirm_prompts();
    assert_eq!(prompts.len(), 1);
    assert_eq!(prompts[0].command, "linear.remove-workspace");
    assert_eq!(stored_key(&ig, ORG).as_deref(), Some(KEY), "the key stays");
    assert_eq!(workspace_ids(&ig), vec![ORG.to_string()]);

    ig.gf.allow();
    let allowed = run(&ig, "linear.remove-workspace", json!({"org_id": ORG})).await;

    assert_eq!(allowed["ok"], true, "{allowed}");
    assert_eq!(stored_key(&ig, ORG), None);
    assert!(workspace_ids(&ig).is_empty());
}

#[tokio::test]
async fn removing_the_active_workspace_clears_the_selection_and_the_sync() {
    let ig = world(FREE);
    seed_active_workspace(&ig, ORG);

    let out = run(&ig, "linear.remove-workspace", json!({"org_id": ORG})).await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(active_org(&ig), None);
    assert_eq!(ig.fake.linear.sync_state().state, "no_key");
    assert_eq!(ig.fake.linear.restart_count(), 1);
}

#[tokio::test]
async fn results_are_snake_case() {
    let ig = world(ON);

    let out = run(&ig, "linear.status", json!({})).await;

    assert_eq!(out["ok"], true, "{out}");
    assert!(out["result"].get("key_on_disk").is_some(), "{out}");
    assert!(out["result"].get("keyOnDisk").is_none(), "{out}");
}

#[tokio::test]
async fn the_workspace_list_is_snake_case_and_flags_the_active_one() {
    let ig = world(ON);
    seed_active_workspace(&ig, ORG);

    let out = run(&ig, "linear.workspaces", json!({})).await;

    assert_eq!(out["ok"], true, "{out}");
    let text = out["result"].to_string();
    assert!(text.contains("org_id"), "{out}");
    assert!(!text.contains("orgId"), "{out}");
    assert!(text.contains(ORG), "{out}");
}

#[tokio::test]
async fn sync_does_not_ask() {
    let ig = world(ON);
    seed_active_workspace(&ig, ORG);

    let out = run(&ig, "linear.sync", json!({})).await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(ig.gf.prompts(), 0);
    assert_eq!(ig.fake.linear.sync_state().state, "syncing");
    assert_eq!(ig.fake.linear.restart_count(), 1);
}

#[tokio::test]
async fn select_teams_persists_the_selection_and_restarts_without_asking() {
    let ig = world(ON);
    seed_active_workspace(&ig, ORG);

    let out = run(&ig, "linear.select-teams", json!({"team_ids": ["t1"]})).await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(ig.gf.prompts(), 0);
    assert_eq!(selected_teams(&ig), vec!["t1".to_string()]);
    assert_eq!(ig.fake.linear.sync_state().state, "syncing");
    assert_eq!(ig.fake.linear.restart_count(), 1);
}

#[tokio::test]
async fn add_validates_the_key_before_storing_it() {
    let ig = linear_world(FREE);

    let out = add(&ig).await;

    assert_eq!(out["ok"], false, "{out}");
    assert_ne!(
        reason(&out),
        "unknown_command",
        "the command must exist: {out}"
    );
    assert!(ig.fake.secrets.store.lock().unwrap().is_empty());
    assert!(workspace_ids(&ig).is_empty());
    assert_eq!(ig.fake.linear.restart_count(), 0);
}

#[tokio::test]
async fn add_stores_the_key_before_recording_the_workspace() {
    let ig = world(FREE);
    ig.fake.secrets.refuse_writes();

    let out = add(&ig).await;

    assert_eq!(out["ok"], false, "{out}");
    assert_ne!(
        reason(&out),
        "unknown_command",
        "the command must exist: {out}"
    );
    assert!(workspace_ids(&ig).is_empty(), "no row without its key");
    assert_eq!(active_org(&ig), None);
}

#[tokio::test]
async fn a_second_workspace_does_not_take_over_the_active_one() {
    let ig = world(FREE);
    seed_active_workspace(&ig, ORG);
    ig.fake.linear.script_organization("org-2", "Second");

    let out = add(&ig).await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(active_org(&ig).as_deref(), Some(ORG));
    assert_eq!(workspace_ids(&ig).len(), 2);
    assert_eq!(stored_key(&ig, "org-2").as_deref(), Some(KEY));
    assert_eq!(ig.fake.linear.restart_count(), 0);
}

#[tokio::test]
async fn set_active_workspace_switches_and_restarts_without_asking() {
    let ig = world(ON);
    seed_active_workspace(&ig, ORG);
    seed_active_workspace(&ig, "org-2");
    ig.gf
        .env
        .ctx
        .with_db(|db| mirror::set_active_org(db.conn(), Some(ORG)))
        .unwrap();

    let out = run(
        &ig,
        "linear.set-active-workspace",
        json!({"org_id": "org-2"}),
    )
    .await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(ig.gf.prompts(), 0);
    assert_eq!(active_org(&ig).as_deref(), Some("org-2"));
    assert_eq!(ig.fake.linear.restart_count(), 1);
}

#[tokio::test]
async fn set_active_workspace_refuses_a_workspace_that_was_never_added() {
    let ig = world(ON);
    seed_active_workspace(&ig, ORG);

    let out = run(
        &ig,
        "linear.set-active-workspace",
        json!({"org_id": "ghost"}),
    )
    .await;

    assert_eq!(out["ok"], false, "{out}");
    assert_ne!(
        reason(&out),
        "unknown_command",
        "the command must exist: {out}"
    );
    assert_eq!(
        active_org(&ig).as_deref(),
        Some(ORG),
        "the mirror is not wiped"
    );
    assert_eq!(ig.fake.linear.restart_count(), 0);
}
