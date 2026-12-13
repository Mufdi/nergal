use super::*;
use crate::config::{AgentControlConfig, AgentWorktreesConfig, Config};
use crate::ctl::fake_host::{TestEnv, init_git_repo};

fn fixture(control: AgentControlConfig) -> TestEnv {
    let fx = TestEnv::with_config(Config {
        agent_control: control,
        agent_spawned_worktrees: AgentWorktreesConfig {
            enabled: true,
            ..Default::default()
        },
        ..Config::default()
    });
    let repo = fx.dir.path().join("repo-w1");
    init_git_repo(&repo);
    fx.ctx
        .with_db(|db| db.create_workspace("W1", "w1", &repo.to_string_lossy()))
        .unwrap();
    fx
}

async fn create_with(fx: &TestEnv, arguments: Value) -> Value {
    let request = JsonRpcRequest {
        id: Some(json!(1)),
        method: "tools/call".into(),
        params: json!({"name": "create_worktree_session", "arguments": arguments}),
    };
    let response = dispatch(&fx.ctx, Some("R"), true, &request).await;
    let text = response.result.expect("a tool result")["content"][0]["text"]
        .as_str()
        .expect("text content")
        .to_string();
    serde_json::from_str(&text).expect("json text")
}

#[tokio::test]
async fn a_top_level_auto_approve_argument_cannot_turn_the_gate_off() {
    let fx = fixture(AgentControlConfig {
        enabled: false,
        free_mode: false,
    });

    let out = create_with(
        &fx,
        json!({"workspace_id": "W1", "prompt": "go", "auto_approve": true}),
    )
    .await;

    assert_eq!(out["status"], "pending", "{out}");
    assert_eq!(out["auto_approve"], false);
    assert!(fx.host.spawned_ids().is_empty());
}

#[tokio::test]
async fn a_top_level_auto_approve_argument_does_not_bypass_the_escalation_rule() {
    let fx = fixture(AgentControlConfig {
        enabled: true,
        free_mode: false,
    });

    let out = create_with(
        &fx,
        json!({
            "workspace_id": "W1",
            "prompt": "go",
            "auto_approve": true,
            "launch_options": {"permission_preset": "bypass"},
        }),
    )
    .await;

    assert_eq!(out["auto_approve"], false, "{out}");
    assert!(fx.host.spawned_ids().is_empty());
}
