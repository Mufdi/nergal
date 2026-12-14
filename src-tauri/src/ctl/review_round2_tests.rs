use serde_json::json;

use super::fake_host::{ConfirmStep, session_row};
use super::host::ConfirmOutcome;
use super::sessions_layout_support::*;

fn world() -> SlEnv {
    let sl = SlEnv::new(ON);
    sl.git_workspace("W1");
    sl.session("S1", "W1", "caller");
    sl.session("S2", "W1", "approver");
    sl
}

fn tail_marked(len: usize) -> String {
    format!("{}TAIL", "c".repeat(len))
}

#[tokio::test]
async fn the_approve_dialog_shows_the_startup_command_whole() {
    let sl = world();
    let command = tail_marked(280);
    sl.pending_request_of(
        "R1",
        "S1",
        "W1",
        crate::mcp::worktree_sessions::RequestKind::Create,
        Some("bypass"),
        Some(&command),
    );
    sl.host
        .script_approve(Ok(session_row("new-1", "W1", "feature")));
    sl.fake()
        .script_confirm(ConfirmStep::Outcome(ConfirmOutcome::Allow));

    sl.run(
        &session_caller("S2"),
        "worktree.approve",
        json!({"request_id": "R1"}),
    )
    .await;

    let lines = details_of(&sl.prompt_json(0));
    assert_eq!(detail(&lines, "Startup command"), Some(command.as_str()));
}

#[tokio::test]
async fn the_approve_dialog_shows_the_prompt_whole() {
    let sl = world();
    let prompt = tail_marked(500);
    sl.pending_request("R1", "S1", "W1");
    sl.host
        .script_approve(Ok(session_row("new-1", "W1", "feature")));
    sl.fake()
        .script_confirm(ConfirmStep::Outcome(ConfirmOutcome::Allow));

    sl.run(
        &session_caller("S2"),
        "worktree.approve",
        json!({"request_id": "R1", "prompt": prompt}),
    )
    .await;

    let lines = details_of(&sl.prompt_json(0));
    let shown = detail(&lines, "Prompt").unwrap_or_default();
    assert!(shown.starts_with(prompt.as_str()), "{}", shown.len());
}

#[tokio::test]
async fn the_create_dialog_shows_an_env_shell_command_whole() {
    let sl = world();
    let command = tail_marked(280);

    sl.run(
        &session_caller("S1"),
        "session.create",
        json!({"workspace_id": "W1", "name": "docs", "permission_preset": "bypass",
               "env_shells": [{"label": "dev", "command": command}]}),
    )
    .await;

    let lines = details_of(&sl.prompt_json(0));
    assert_eq!(detail(&lines, "Env shell dev"), Some(command.as_str()));
}

#[tokio::test]
async fn the_env_shell_arguments_show_the_command_whole() {
    let sl = world();
    let command = tail_marked(280);

    sl.run(
        &session_caller("S1"),
        "workspace.set-env-shells",
        json!({"workspace_id": "W1", "suggestions": [{"label": "dev", "command": command}]}),
    )
    .await;

    let shown = sl.prompt_json(0)["args_pretty"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    assert!(shown.contains(&command), "{shown}");
}

#[tokio::test]
async fn an_env_shell_command_over_the_executing_max_is_refused_before_the_dialog() {
    let sl = world();

    let out = sl
        .run(
            &session_caller("S1"),
            "workspace.set-env-shells",
            json!({"workspace_id": "W1", "suggestions": [{"label": "dev", "command": "c".repeat(301)}]}),
        )
        .await;

    assert_eq!(out["error"]["reason"], "invalid_args", "{out}");
    assert!(sl.fake().confirm_prompts().is_empty());
}

#[tokio::test]
async fn an_approve_prompt_override_past_the_maximum_is_refused_before_the_dialog() {
    let sl = world();
    sl.pending_request("R1", "S1", "W1");

    let out = sl
        .run(
            &session_caller("S2"),
            "worktree.approve",
            json!({"request_id": "R1", "prompt": "p".repeat(16_001)}),
        )
        .await;

    assert_eq!(out["error"]["reason"], "invalid_args", "{out}");
    assert!(sl.fake().confirm_prompts().is_empty());
}

#[tokio::test]
async fn a_busy_target_is_refused_before_any_dialog() {
    let sl = world();
    sl.session("S3", "W1", "busy");
    sl.make_live("S3", crate::agents::AgentId::claude_code());
    sl.env.ctx.agents.set_permission_mode("S3", "default");
    sl.delivery
        .set_reason(Some(crate::mcp::delivery::NotReady::Running));

    let out = sl
        .run(
            &session_caller("S1"),
            "session.send",
            json!({"session_id": "S3", "text": "!ls"}),
        )
        .await;

    assert_eq!(out["error"]["reason"], "not_ready", "{out}");
    assert!(sl.fake().confirm_prompts().is_empty());
}

fn push_world() -> SlEnv {
    let sl = world();
    sl.session("S3", "W1", "feature-x");
    sl.fake()
        .script_frontend("layout.get", vec![Ok(json!({"active_session_id": "S3"}))]);
    sl.fake()
        .script_frontend("ui.action", vec![Ok(json!({"ran": true}))]);
    sl.fake()
        .script_confirm(ConfirmStep::Outcome(ConfirmOutcome::Allow));
    sl
}

#[tokio::test]
async fn a_destructive_action_without_a_session_names_the_active_one_in_the_dialog() {
    let sl = push_world();

    sl.run(
        &session_caller("S1"),
        "ui.action",
        json!({"id": "push-session"}),
    )
    .await;

    let lines = details_of(&sl.prompt_json(0));
    assert_eq!(
        detail(&lines, "Session"),
        Some("feature-x (S3)"),
        "{lines:?}"
    );
}

#[tokio::test]
async fn a_destructive_action_is_pinned_to_the_session_the_dialog_named() {
    let sl = push_world();

    sl.run(
        &session_caller("S1"),
        "ui.action",
        json!({"id": "push-session"}),
    )
    .await;

    let sent = &sl.fake().calls_to("ui.action")[0].args;
    assert_eq!(sent["session_id"], "S3", "{sent}");
}

#[tokio::test]
async fn a_destructive_action_with_a_session_names_that_session() {
    let sl = world();
    sl.fake()
        .script_frontend("ui.action", vec![Ok(json!({"ran": true}))]);
    sl.fake()
        .script_confirm(ConfirmStep::Outcome(ConfirmOutcome::Allow));

    sl.run(
        &session_caller("S1"),
        "ui.action",
        json!({"id": "push-session", "session_id": "S2"}),
    )
    .await;

    let lines = details_of(&sl.prompt_json(0));
    assert_eq!(
        detail(&lines, "Session"),
        Some("approver (S2)"),
        "{lines:?}"
    );
}
