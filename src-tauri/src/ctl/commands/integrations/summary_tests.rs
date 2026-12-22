use serde_json::{Value, json};

use super::support::Ig;
use crate::config::{AgentControlConfig, Config, SummaryBackend};
use crate::ctl::commands::git_files_support::{FREE, ON, caller, reason};
use crate::ctl::fake_host::{read_config, write_config};

const KEY: &str = "sk-example-123";

fn world(control: AgentControlConfig, change: impl FnOnce(&mut Config)) -> Ig {
    let ig = Ig::new(control);
    let mut cfg = read_config(&ig.gf.env.config_path);
    change(&mut cfg);
    write_config(&ig.gf.env.config_path, &cfg);
    ig
}

fn summary_of(ig: &Ig) -> crate::config::SummaryConfig {
    read_config(&ig.gf.env.config_path).summary
}

async fn set(ig: &Ig, args: Value) -> Value {
    ig.run(&caller("S1"), "summary.set", args).await
}

#[tokio::test]
async fn the_key_never_leaves_the_keyring() {
    let ig = world(FREE, |_| {});

    let stored = ig
        .run(
            &caller("S1"),
            "summary.set-api-key",
            json!({"api_key": KEY}),
        )
        .await;
    let settings = ig.run(&caller("S1"), "settings.get", json!({})).await;
    let activity = ig.run(&caller("S1"), "activity.list", json!({})).await;
    let listed = ig.run(&caller("S1"), "summary.get", json!({})).await;

    assert_eq!(stored["ok"], true, "{stored}");
    assert!(ig.fake.secrets.holds(KEY), "the key was not stored");
    for (name, output) in [
        ("set-api-key", &stored),
        ("settings.get", &settings),
        ("activity.list", &activity),
        ("summary.get", &listed),
    ] {
        assert!(!output.to_string().contains(KEY), "{name} leaked the key");
    }
    let config_file = std::fs::read_to_string(&ig.gf.env.config_path).unwrap();
    assert!(!config_file.contains(KEY), "the config file holds the key");
    let rows = serde_json::to_string(&ig.gf.env.rows()).unwrap();
    assert!(!rows.contains(KEY), "the activity log holds the key");
}

#[tokio::test]
async fn get_reports_only_presence() {
    let ig = world(FREE, |_| {});
    let before = ig.run(&caller("S1"), "summary.get", json!({})).await;
    ig.run(
        &caller("S1"),
        "summary.set-api-key",
        json!({"api_key": KEY}),
    )
    .await;

    let after = ig.run(&caller("S1"), "summary.get", json!({})).await;

    assert_eq!(before["result"]["has_api_key"], false, "{before}");
    assert_eq!(after["result"]["has_api_key"], true, "{after}");
    let fields = after["result"].as_object().unwrap();
    assert!(
        fields
            .keys()
            .all(|name| !name.contains("key") || name == "has_api_key"),
        "a key field is returned: {after}"
    );
    assert!(!after.to_string().contains(KEY));
}

#[tokio::test]
async fn turning_summaries_on_asks() {
    let ig = world(ON, |cfg| cfg.summary.backend = SummaryBackend::Off);
    ig.gf.deny();

    let out = set(&ig, json!({"backend": "agent_cli"})).await;

    assert_eq!(ig.gf.prompts(), 1, "{out}");
    assert_eq!(reason(&out), "confirmation_denied", "{out}");
    assert_eq!(summary_of(&ig).backend, SummaryBackend::Off);

    ig.gf.allow();
    let allowed = set(&ig, json!({"backend": "agent_cli"})).await;

    assert_eq!(allowed["ok"], true, "{allowed}");
    assert_eq!(summary_of(&ig).backend, SummaryBackend::AgentCli);
}

#[tokio::test]
async fn turning_summaries_off_does_not_ask() {
    let ig = world(ON, |cfg| cfg.summary.backend = SummaryBackend::AgentCli);

    let out = set(&ig, json!({"backend": "off"})).await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(ig.gf.prompts(), 0);
    assert_eq!(summary_of(&ig).backend, SummaryBackend::Off);
}

#[tokio::test]
async fn turning_summaries_off_keeps_the_rest() {
    let ig = world(ON, |cfg| {
        cfg.summary.backend = SummaryBackend::AgentCli;
        cfg.summary.agent_command = Some("sumcmd".into());
        cfg.summary.api_base_url = Some("https://llm.example.invalid/v1".into());
        cfg.summary.api_model = Some("model-x".into());
        cfg.summary.disabled_projects = vec!["/work/skipped".into()];
    });

    let out = set(&ig, json!({"backend": "off"})).await;

    assert_eq!(out["ok"], true, "{out}");
    let kept = summary_of(&ig);
    assert_eq!(kept.backend, SummaryBackend::Off);
    assert_eq!(kept.agent_command.as_deref(), Some("sumcmd"));
    assert_eq!(
        kept.api_base_url.as_deref(),
        Some("https://llm.example.invalid/v1")
    );
    assert_eq!(kept.api_model.as_deref(), Some("model-x"));
    assert_eq!(kept.disabled_projects, vec!["/work/skipped".to_string()]);
}

#[tokio::test]
async fn project_opt_out_canonicalizes_the_path() {
    let ig = world(ON, |_| {});
    let real = ig.gf.root().join("project");
    std::fs::create_dir_all(&real).unwrap();
    let link = ig.gf.root().join("project-link");
    std::os::unix::fs::symlink(&real, &link).unwrap();
    let canonical = Config::canonicalize_project_path(&real);

    let via_link = ig
        .run(
            &caller("S1"),
            "summary.set-project-disabled",
            json!({"project_path": link.to_string_lossy(), "disabled": true}),
        )
        .await;
    let via_real = ig
        .run(
            &caller("S1"),
            "summary.set-project-disabled",
            json!({"project_path": real.to_string_lossy(), "disabled": true}),
        )
        .await;

    assert_eq!(via_link["ok"], true, "{via_link}");
    assert_eq!(via_real["ok"], true, "{via_real}");
    assert_eq!(summary_of(&ig).disabled_projects, vec![canonical]);
    assert_eq!(ig.gf.prompts(), 0);
}

#[tokio::test]
async fn opting_a_project_back_in_asks() {
    let ig = world(ON, |_| {});
    let project = ig.gf.root().join("project");
    std::fs::create_dir_all(&project).unwrap();
    let canonical = Config::canonicalize_project_path(&project);
    let args =
        |disabled: bool| json!({"project_path": project.to_string_lossy(), "disabled": disabled});
    ig.run(&caller("S1"), "summary.set-project-disabled", args(true))
        .await;
    assert_eq!(ig.gf.prompts(), 0, "opting out must not ask");
    ig.gf.deny();

    let denied = ig
        .run(&caller("S1"), "summary.set-project-disabled", args(false))
        .await;

    assert_eq!(ig.gf.prompts(), 1, "{denied}");
    assert_eq!(reason(&denied), "confirmation_denied", "{denied}");
    assert_eq!(summary_of(&ig).disabled_projects, vec![canonical.clone()]);

    ig.gf.allow();
    let allowed = ig
        .run(&caller("S1"), "summary.set-project-disabled", args(false))
        .await;

    assert_eq!(allowed["ok"], true, "{allowed}");
    assert!(summary_of(&ig).disabled_projects.is_empty());
}
