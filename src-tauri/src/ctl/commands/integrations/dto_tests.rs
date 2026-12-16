use serde_json::{Value, json};

use super::support::{Ig, keys_with_uppercase, script_release};
use crate::ctl::commands::git_files_support::{ON, caller};
use crate::ctl::fake_host::{read_config, write_config};

const OVERRIDE_KEY: &str = "/work/MyApp";

fn fixture() -> Ig {
    let ig = Ig::new(ON);
    ig.seed_team_with_states("t1", &[("s1", "Done")]);
    ig.seed_issue("t1", "i1", "FRI-1");
    ig.gf.workspace("W1");
    ig.gf.session("S1", "W1");
    ig.seed_vault("W1");
    script_release(&ig.fake, &["Nergal_0.6.0_amd64.deb"]);
    ig.fake.http.script_json(
        "status.claude.com",
        json!({
            "page": {"name": "Claude", "url": "https://status.example.invalid"},
            "status": {"indicator": "minor", "description": "Partially degraded"},
            "components": [{"name": "API", "status": "degraded_performance"}],
            "incidents": [],
        }),
    );
    let mut cfg = read_config(&ig.gf.env.config_path);
    cfg.agent_overrides
        .insert(OVERRIDE_KEY.into(), "codex".into());
    write_config(&ig.gf.env.config_path, &cfg);
    ig
}

#[tokio::test]
async fn every_read_result_is_snake_case() {
    let ig = fixture();
    let reads = [
        ("linear.status", json!({})),
        ("linear.teams", json!({})),
        ("linear.issues", json!({})),
        ("linear.issue", json!({"issue": "FRI-1"})),
        ("linear.projects", json!({})),
        ("linear.workspaces", json!({})),
        ("linear.closed-out", json!({})),
        ("obsidian.config-get", json!({"workspace_id": "W1"})),
        ("obsidian.pins", json!({"session_id": "S1"})),
        ("summary.get", json!({})),
        ("agent.list", json!({})),
        ("agent.overrides", json!({})),
        ("agent.resolve", json!({"project_path": OVERRIDE_KEY})),
        ("hooks.status", json!({})),
        ("updater.check", json!({})),
        ("system.health", json!({})),
        ("provider.status", json!({"provider": "claude"})),
        ("browser.ports", json!({})),
        ("session.worktree-status", json!({"session_id": "S1"})),
        ("crosssession.threads", json!({})),
        ("crosssession.conversations", json!({})),
        ("crosssession.unread-counts", json!({})),
        ("crosssession.live-sessions", json!({})),
    ];

    for (command, args) in reads {
        let out = ig.run(&caller("S1"), command, args).await;

        assert_eq!(out["ok"], true, "{command}: {out}");
        let mut found = Vec::new();
        keys_with_uppercase(&out["result"], &["overrides", "counts"], &mut found);
        assert!(found.is_empty(), "{command} has camelCase keys {found:?}");
    }
}

#[tokio::test]
async fn map_keys_are_data_and_survive_unchanged() {
    let ig = fixture();

    let out = ig.run(&caller("S1"), "agent.overrides", json!({})).await;

    assert_eq!(out["ok"], true, "{out}");
    let text = out["result"].to_string();
    assert!(text.contains(OVERRIDE_KEY), "{text}");
    assert!(!text.contains("/work/my_app"), "{text}");
}

#[tokio::test]
async fn the_status_result_holds_snake_case_names() {
    let ig = fixture();

    let out = ig.run(&caller("S1"), "linear.status", json!({})).await;

    let text: Value = out["result"].clone();
    assert_eq!(out["ok"], true, "{out}");
    assert!(text.get("key_on_disk").is_some(), "{text}");
    assert!(text.get("keyOnDisk").is_none(), "{text}");
}
