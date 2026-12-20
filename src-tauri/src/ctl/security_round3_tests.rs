use serde_json::json;

use super::sessions_layout_support::*;
use crate::config::{AgentWorktreesConfig, Config};
use crate::mcp::worktree_sessions::PendingWorktreeRequest;

fn with_default_agent(agent: Option<&str>) -> SlEnv {
    let sl = SlEnv::with_config(Config {
        agent_control: ON,
        agent_spawned_worktrees: AgentWorktreesConfig {
            enabled: true,
            ..Default::default()
        },
        default_agent: agent.map(String::from),
        ..Config::default()
    });
    sl.git_workspace("W1");
    sl.session("S1", "W1", "caller");
    sl.session("S2", "W1", "other");
    sl
}

#[tokio::test]
async fn settings_set_refuses_a_default_agent_the_registry_does_not_know() {
    let sl = with_default_agent(None);

    for bad in ["Claude-Code", "nope", ""] {
        let out = sl
            .run(
                &session_caller("S1"),
                "settings.set",
                json!({"key": "default_agent", "value": bad}),
            )
            .await;

        assert_eq!(reason(&out), "invalid_args", "{bad}: {out}");
    }
    assert_eq!(sl.ctx().ctl.config.load_read_only().default_agent, None);
}

#[tokio::test]
async fn settings_set_accepts_a_registered_default_agent_and_null() {
    let sl = with_default_agent(None);

    for value in [json!("codex"), json!(null)] {
        let out = sl
            .run(
                &session_caller("S1"),
                "settings.set",
                json!({"key": "default_agent", "value": value}),
            )
            .await;

        assert_eq!(out["ok"], true, "{out}");
    }
}

#[tokio::test]
async fn a_stale_default_agent_resolves_like_the_executor_and_still_asks_for_auto() {
    let sl = with_default_agent(Some("Claude-Code"));

    sl.run(
        &session_caller("S1"),
        "session.create-worktree",
        json!({"workspace_id": "W1", "prompt": "go", "permission_preset": "auto"}),
    )
    .await;

    assert_eq!(sl.fake().confirm_prompts().len(), 1);
}

#[tokio::test]
async fn the_agent_the_dialog_named_is_the_agent_that_launches() {
    let sl = with_default_agent(Some("codex"));

    let out = sl
        .run(
            &session_caller("S1"),
            "session.create-worktree",
            json!({"workspace_id": "W1", "prompt": "go", "permission_preset": "accept-edits"}),
        )
        .await;

    let prompts = sl.fake().confirm_prompts();
    assert_eq!(prompts.len(), 1, "{out}");
    let lines = details_of(&sl.prompt_json(0));
    assert_eq!(detail(&lines, "Agent"), Some("codex"));
    let built = sl.fake().build_calls();
    assert_eq!(built.len(), 1, "{out}");
    assert_eq!(built[0].agent.as_deref(), Some("codex"));
}

#[test]
fn the_gate_escalation_check_resolves_a_stale_default_like_the_executor() {
    let config = Config {
        default_agent: Some("Claude-Code".into()),
        ..Config::default()
    };
    let request = PendingWorktreeRequest {
        settings_cwd: None,
        id: "R1".into(),
        kind: crate::mcp::worktree_sessions::RequestKind::Create,
        requesting_session: "S1".into(),
        workspace_id: "W1".into(),
        repo_path: std::path::PathBuf::from("repo"),
        branch_name: None,
        prompt: "go".into(),
        agent: None,
        permission_preset: Some("auto".into()),
        startup_command: None,
        allow_skip_in_cycle: false,
        launch_options: None,
        created_at: 0,
        timeout_secs: 60,
    };

    assert!(crate::mcp::worktree_sessions::request_escalates(
        &request, &config
    ));
}

#[tokio::test]
async fn renaming_another_session_asks_and_names_its_workspace_and_branch() {
    let sl = with_default_agent(None);

    sl.run(
        &session_caller("S1"),
        "session.rename",
        json!({"session_id": "S2", "name": "scratch"}),
    )
    .await;

    assert_eq!(sl.fake().confirm_prompts().len(), 1);
    let lines = details_of(&sl.prompt_json(0));
    assert_eq!(detail(&lines, "Session"), Some("S2"));
    assert!(detail(&lines, "Name").is_some(), "{lines:?}");
    assert!(detail(&lines, "Workspace").is_some(), "{lines:?}");
    assert!(detail(&lines, "Branch").is_some(), "{lines:?}");
}

#[tokio::test]
async fn renaming_your_own_session_does_not_ask() {
    let sl = with_default_agent(None);

    let out = sl
        .run(
            &session_caller("S1"),
            "session.rename",
            json!({"session_id": "S1", "name": "mine"}),
        )
        .await;

    assert_eq!(out["ok"], true, "{out}");
    assert!(sl.fake().confirm_prompts().is_empty());
}

#[tokio::test]
async fn denying_a_request_of_another_session_tells_the_user_without_a_dialog() {
    let sl = with_default_agent(None);
    sl.pending_request("R1", "S2", "W1");

    let out = sl
        .run(
            &session_caller("S1"),
            "worktree.deny",
            json!({"request_id": "R1"}),
        )
        .await;

    assert_eq!(out["ok"], true, "{out}");
    assert!(sl.fake().confirm_prompts().is_empty());
    let notices = sl.fake().emitted("ctl:notice");
    assert_eq!(notices.len(), 1, "{notices:?}");
    let text = notices[0].to_string();
    assert!(text.contains("agent S1"), "{text}");
    assert!(text.contains("R1"), "{text}");
}

#[tokio::test]
async fn the_requester_denying_its_own_request_is_silent() {
    let sl = with_default_agent(None);
    sl.pending_request("R1", "S1", "W1");

    let out = sl
        .run(
            &session_caller("S1"),
            "worktree.deny",
            json!({"request_id": "R1"}),
        )
        .await;

    assert_eq!(out["ok"], true, "{out}");
    assert!(sl.fake().emitted("ctl:notice").is_empty());
}

async fn dialog_lines(command: &str, args: serde_json::Value) -> Vec<(String, String)> {
    let sl = with_default_agent(None);
    sl.session("S3", "W1", "target");
    sl.run(&session_caller("S1"), command, args).await;
    assert_eq!(
        sl.fake().confirm_prompts().len(),
        1,
        "{command} asked no dialog"
    );
    details_of(&sl.prompt_json(0))
}

#[tokio::test]
async fn every_dialog_that_names_a_target_session_shows_its_workspace_and_branch() {
    for (command, args, label) in [
        ("session.delete", json!({"session_id": "S3"}), "Workspace"),
        (
            "session.rename",
            json!({"session_id": "S3", "name": "x"}),
            "Workspace",
        ),
        (
            "ui.action",
            json!({"id": "close-session", "session_id": "S3"}),
            "Workspace",
        ),
    ] {
        let lines = dialog_lines(command, args).await;

        assert!(detail(&lines, label).is_some(), "{command}: {lines:?}");
        assert!(detail(&lines, "Branch").is_some(), "{command}: {lines:?}");
    }
}

#[tokio::test]
async fn the_approve_dialog_shows_where_the_requester_lives() {
    let sl = with_default_agent(None);
    sl.pending_request_of(
        "R1",
        "S2",
        "W1",
        crate::mcp::worktree_sessions::RequestKind::Create,
        Some("bypass"),
        None,
    );

    sl.run(
        &session_caller("S1"),
        "worktree.approve",
        json!({"request_id": "R1"}),
    )
    .await;

    let lines = details_of(&sl.prompt_json(0));
    assert!(detail(&lines, "Requester workspace").is_some(), "{lines:?}");
    assert!(detail(&lines, "Requester branch").is_some(), "{lines:?}");
}
