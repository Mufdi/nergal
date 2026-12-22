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
async fn code_that_runs_is_never_cut() {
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

    let over = world();
    let out = over
        .run(
            &session_caller("S1"),
            "workspace.set-env-shells",
            json!({"workspace_id": "W1", "suggestions": [{"label": "dev", "command": "c".repeat(301)}]}),
        )
        .await;

    assert_eq!(out["error"]["reason"], "invalid_args", "{out}");
    assert!(over.fake().confirm_prompts().is_empty());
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
async fn a_busy_target_is_refused_before_the_dialog() {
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
async fn a_destructive_shortcut_is_pinned_to_the_session_the_dialog_named() {
    let sl = push_world();

    sl.run(
        &session_caller("S1"),
        "ui.action",
        json!({"id": "push-session"}),
    )
    .await;

    let sent = &sl.fake().calls_to("ui.action")[0].args;
    assert_eq!(sent["session_id"], "S3", "{sent}");
    let lines = details_of(&sl.prompt_json(0));
    assert_eq!(
        detail(&lines, "Session"),
        Some("feature-x (S3)"),
        "{lines:?}"
    );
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

#[tokio::test]
async fn focus_shortcut_of_the_gate_is_not_agent_facing() {
    let sl = world();

    let out = sl
        .run(
            &session_caller("S1"),
            "ui.action",
            json!({"id": "focus-worktree-gate"}),
        )
        .await;

    assert_eq!(out["error"]["reason"], "not_agent_facing", "{out}");
    assert!(sl.fake().calls_to("ui.action").is_empty());
}

async fn worktree_asks(extra: serde_json::Value) -> (bool, SlEnv) {
    let sl = world();
    let mut args = json!({"workspace_id": "W1", "prompt": "go"});
    for (key, value) in extra.as_object().cloned().unwrap_or_default() {
        args[key] = value;
    }
    sl.run(&session_caller("S1"), "session.create-worktree", args)
        .await;
    (!sl.fake().confirm_prompts().is_empty(), sl)
}

#[tokio::test]
async fn codex_accept_edits_asks_in_session_create_worktree() {
    for (agent, preset, asks) in [
        ("codex", "accept-edits", true),
        ("claude-code", "auto", true),
        ("claude-code", "accept-edits", false),
        ("codex", "auto", false),
    ] {
        let (asked, _) = worktree_asks(json!({"agent": agent, "permission_preset": preset})).await;

        assert_eq!(asked, asks, "{agent} {preset}");
    }
}

#[tokio::test]
async fn create_worktree_without_an_agent_uses_the_project_default() {
    let (asked, _) = worktree_asks(json!({"permission_preset": "auto"})).await;

    assert!(asked);
}

#[tokio::test]
async fn create_worktree_asks_for_a_prompt_that_runs_as_a_command() {
    let (asked, sl) = worktree_asks(json!({"prompt": "!rm -rf build"})).await;

    assert!(asked);
    assert!(
        sl.prompt_json(0)["why"]
            .as_str()
            .unwrap_or_default()
            .contains("runs it as a command")
    );
}

#[tokio::test]
async fn create_worktree_shows_the_prompt_whole_and_refuses_one_past_the_maximum() {
    let long = tail_marked(900);
    let (_, sl) = worktree_asks(json!({"prompt": format!("!{long}")})).await;
    let lines = details_of(&sl.prompt_json(0));
    assert!(
        detail(&lines, "Prompt").is_some_and(|shown| shown.ends_with("TAIL")),
        "{lines:?}"
    );

    let sl = world();
    let out = sl
        .run(
            &session_caller("S1"),
            "session.create-worktree",
            json!({"workspace_id": "W1", "prompt": "p".repeat(16_001)}),
        )
        .await;
    assert_eq!(out["error"]["reason"], "invalid_args", "{out}");
    assert!(sl.fake().confirm_prompts().is_empty());
}

#[tokio::test]
async fn free_mode_turned_off_during_the_precheck() {
    let sl = SlEnv::new(FREE);
    sl.git_workspace("W1");
    sl.session("S1", "W1", "caller");
    sl.session("S3", "W1", "feature-x");
    sl.fake()
        .script_frontend("layout.get", vec![Ok(json!({"active_session_id": "S3"}))]);
    sl.fake()
        .script_frontend("ui.action", vec![Ok(json!({"ran": true}))]);
    sl.fake()
        .script_confirm(ConfirmStep::Outcome(ConfirmOutcome::Deny));
    let path = sl.env.config_path.clone();
    sl.fake().on_frontend_call(move |command| {
        if command == "layout.get" {
            let mut cfg = crate::ctl::fake_host::read_config(&path);
            cfg.agent_control.free_mode = false;
            crate::ctl::fake_host::write_config(&path, &cfg);
        }
    });

    let out = sl
        .run(
            &session_caller("S1"),
            "ui.action",
            json!({"id": "push-session"}),
        )
        .await;

    assert_eq!(out["error"]["reason"], "confirmation_denied", "{out}");
    assert!(sl.fake().calls_to("ui.action").is_empty());
}

#[tokio::test]
async fn a_destructive_action_that_cannot_be_pinned_is_refused() {
    for layout in [
        Err(crate::ctl::CtlError::new("frontend_timeout", "no answer")),
        Ok(json!({"active_session_id": null})),
        Ok(json!({})),
    ] {
        let sl = world();
        sl.fake().script_frontend("layout.get", vec![layout]);
        sl.fake()
            .script_frontend("ui.action", vec![Ok(json!({"ran": true}))]);

        let out = sl
            .run(
                &session_caller("S1"),
                "ui.action",
                json!({"id": "push-session"}),
            )
            .await;

        assert_eq!(out["error"]["reason"], "not_available", "{out}");
        assert!(sl.fake().calls_to("ui.action").is_empty());
        assert!(sl.fake().confirm_prompts().is_empty());
    }
}
