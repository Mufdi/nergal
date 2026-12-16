use serde_json::{Value, json};

use super::support::Ig;
use crate::ctl::commands::git_files_support::{ON, caller, reason};
use crate::ctl::fake_host::{read_config, write_config};

const PROJECT: &str = "/work/app";

async fn resolve(ig: &Ig) -> Value {
    ig.run(
        &caller("S1"),
        "agent.resolve",
        json!({"project_path": PROJECT}),
    )
    .await
}

async fn override_with(ig: &Ig, agent: Value) -> Value {
    ig.run(
        &caller("S1"),
        "agent.override-set",
        json!({"project_path": PROJECT, "agent": agent}),
    )
    .await
}

#[tokio::test]
async fn an_override_decides_the_agent_of_a_project() {
    let ig = Ig::new(ON);

    let set = override_with(&ig, json!("codex")).await;
    let out = resolve(&ig).await;

    assert_eq!(set["ok"], true, "{set}");
    assert_eq!(out["result"]["agent"], "codex", "{out}");
    assert_eq!(ig.gf.prompts(), 0);
}

#[tokio::test]
async fn an_unknown_agent_is_refused_and_changes_nothing() {
    let ig = Ig::new(ON);

    let out = override_with(&ig, json!("nope")).await;

    assert_eq!(reason(&out), "unknown_agent", "{out}");
    assert!(
        read_config(&ig.gf.env.config_path)
            .agent_overrides
            .is_empty()
    );
}

#[tokio::test]
async fn null_removes_an_override() {
    let ig = Ig::new(ON);
    override_with(&ig, json!("codex")).await;

    let removed = override_with(&ig, Value::Null).await;
    let listed = ig.run(&caller("S1"), "agent.overrides", json!({})).await;

    assert_eq!(removed["ok"], true, "{removed}");
    assert!(!listed["result"].to_string().contains(PROJECT), "{listed}");
    assert!(
        read_config(&ig.gf.env.config_path)
            .agent_overrides
            .is_empty()
    );
}

#[tokio::test]
async fn resolve_prefers_the_override_then_the_default_then_claude_code() {
    let ig = Ig::new(ON);

    let fallback = resolve(&ig).await;
    let mut cfg = read_config(&ig.gf.env.config_path);
    cfg.default_agent = Some("codex".into());
    write_config(&ig.gf.env.config_path, &cfg);
    let default = resolve(&ig).await;
    override_with(&ig, json!("claude-code")).await;
    let overridden = resolve(&ig).await;

    assert_eq!(fallback["result"]["agent"], "claude-code", "{fallback}");
    assert_eq!(default["result"]["agent"], "codex", "{default}");
    assert_eq!(overridden["result"]["agent"], "claude-code", "{overridden}");
}

#[tokio::test]
async fn rescan_runs_the_settings_rescan_once() {
    let ig = Ig::new(ON);

    let out = ig.run(&caller("S1"), "agent.rescan", json!({})).await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(ig.fake.app.rescan_count(), 1);
    assert_eq!(ig.gf.prompts(), 0);
}

#[tokio::test]
async fn list_returns_the_registered_agents_without_asking() {
    let ig = Ig::new(ON);

    let out = ig.run(&caller("S1"), "agent.list", json!({})).await;

    assert_eq!(out["ok"], true, "{out}");
    let text = out["result"].to_string();
    assert!(text.contains("claude-code"), "{text}");
    assert_eq!(ig.gf.prompts(), 0);
}
