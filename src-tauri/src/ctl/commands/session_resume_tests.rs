use crate::agents::AgentId;
use crate::ctl::sessions_layout_support::*;
use crate::mcp::CallerInfo;
use crate::models::{LaunchOptions, PermissionPreset};
use serde_json::{Value, json};

fn world() -> SlEnv {
    let sl = SlEnv::new(ON);
    sl.git_workspace("W1");
    sl.session("CALLER", "W1", "caller");
    sl
}

async fn resume(sl: &SlEnv, caller: &CallerInfo, args: Value) -> Value {
    sl.run(caller, "session.resume", args).await
}

#[tokio::test]
async fn reviving_an_ended_session_with_a_message_resumes_and_opens_it() {
    let sl = world();
    sl.session_with("S5", "W1", "claude-code", None);

    let out = resume(
        &sl,
        &session_caller("CALLER"),
        json!({"session_id": "S5", "message": "continue with the failing test"}),
    )
    .await;

    assert_eq!(out["ok"], true, "{out}");
    let calls = sl.host.resumed();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].session_id, "S5");
    assert_eq!(calls[0].requester.as_deref(), Some("CALLER"));
    assert_eq!(
        calls[0].message.as_deref(),
        Some("continue with the failing test")
    );
    let activation = sl.fake().calls_to("session.activate-new");
    assert_eq!(activation.len(), 1);
    assert_eq!(activation[0].args["kind"], "resume");
}

#[tokio::test]
async fn a_live_session_points_to_session_send() {
    let sl = world();
    sl.session_with("S1x", "W1", "claude-code", None);
    sl.make_live("S1x", AgentId::claude_code());

    let out = resume(&sl, &session_caller("CALLER"), json!({"session_id": "S1x"})).await;

    assert_eq!(reason(&out), "session_live", "{out}");
    assert!(
        out["error"]["hint"]
            .as_str()
            .unwrap()
            .contains("session.send")
    );
    assert!(sl.host.resumed().is_empty());
}

#[tokio::test]
async fn a_session_whose_tab_is_still_open_on_a_dead_terminal_is_tab_open() {
    let sl = world();
    sl.session_with("S5", "W1", "claude-code", None);
    sl.fake()
        .script_frontend("session.tabs", vec![Ok(json!({"session_ids": ["S5"]}))]);

    let out = resume(&sl, &session_caller("CALLER"), json!({"session_id": "S5"})).await;

    assert_eq!(reason(&out), "tab_open", "{out}");
    assert!(out["error"]["hint"].as_str().unwrap().contains("close"));
    assert!(sl.host.resumed().is_empty());
}

#[tokio::test]
async fn an_unknown_session_is_refused() {
    let sl = world();

    let out = resume(
        &sl,
        &session_caller("CALLER"),
        json!({"session_id": "ghost"}),
    )
    .await;

    assert_eq!(reason(&out), "unknown_session", "{out}");
}

#[tokio::test]
async fn a_message_for_an_agent_without_a_launch_prompt_needs_a_session_requester() {
    let sl = world();
    sl.session_with("S6", "W1", "codex", None);

    let external_out = resume(
        &sl,
        &external(),
        json!({"session_id": "S6", "message": "go"}),
    )
    .await;

    assert_eq!(
        reason(&external_out),
        "message_unavailable",
        "{external_out}"
    );
    assert!(sl.host.resumed().is_empty(), "the session stays dormant");
}

#[tokio::test]
async fn a_message_with_cross_session_messaging_off_is_unavailable_for_codex() {
    let sl = SlEnv::with_config(crate::config::Config {
        agent_control: ON,
        cross_session: crate::config::CrossSessionConfig {
            enabled: false,
            max_hops: 4,
            deadline_secs: 1800,
        },
        ..Default::default()
    });
    sl.git_workspace("W1");
    sl.session("CALLER", "W1", "caller");
    sl.session_with("S6", "W1", "codex", None);

    let out = resume(
        &sl,
        &session_caller("CALLER"),
        json!({"session_id": "S6", "message": "go"}),
    )
    .await;

    assert_eq!(reason(&out), "message_unavailable", "{out}");
    assert!(sl.host.resumed().is_empty());
}

#[tokio::test]
async fn an_agent_that_takes_a_launch_prompt_accepts_a_message_from_an_external_caller() {
    let sl = world();
    sl.session_with("S5", "W1", "claude-code", None);

    let out = resume(
        &sl,
        &external(),
        json!({"session_id": "S5", "message": "go"}),
    )
    .await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(sl.host.resumed()[0].requester, None);
}

#[tokio::test]
async fn a_resume_is_not_subject_to_the_worktree_cap_or_the_disk_check() {
    let mut sl = world();
    sl.session_with("S5", "W1", "claude-code", None);
    sl.fake().set_worktree_count(Some(99));
    sl.env.ctx.ctl.free_disk = std::sync::Arc::new(|_| 1024);

    let out = resume(&sl, &session_caller("CALLER"), json!({"session_id": "S5"})).await;

    assert_eq!(out["ok"], true, "{out}");
}

#[tokio::test]
async fn an_unconfirmed_resume_counts_towards_the_auto_cap_and_a_confirmed_one_does_not() {
    let sl = world();
    sl.session_with("S5", "W1", "claude-code", None);
    sl.session_with(
        "S8",
        "W1",
        "claude-code",
        Some(LaunchOptions {
            permission_preset: PermissionPreset::Bypass,
            ..Default::default()
        }),
    );
    fill_auto_cap(&sl, 10);

    let plain = resume(&sl, &session_caller("CALLER"), json!({"session_id": "S5"})).await;
    let confirmed = resume(&sl, &session_caller("CALLER"), json!({"session_id": "S8"})).await;

    assert_eq!(reason(&plain), "rate_limited", "{plain}");
    assert_eq!(confirmed["ok"], true, "{confirmed}");
}

#[tokio::test]
async fn a_target_in_its_delete_grace_window_is_not_revived() {
    let sl = world();
    sl.session_with("S5", "W1", "claude-code", None);
    sl.fake().script_frontend(
        "ui.pending-deletes",
        vec![Ok(json!({"session_ids": ["S5"], "workspace_ids": []}))],
    );

    let out = resume(&sl, &session_caller("CALLER"), json!({"session_id": "S5"})).await;

    assert_eq!(reason(&out), "pending_delete", "{out}");
    assert!(sl.host.resumed().is_empty());
}

#[tokio::test]
async fn a_failed_revive_is_reported_as_failed() {
    let sl = world();
    sl.session_with("S5", "W1", "claude-code", None);
    sl.host.script_resume(Err("the worktree is gone".into()));

    let out = resume(&sl, &session_caller("CALLER"), json!({"session_id": "S5"})).await;

    assert_eq!(reason(&out), "failed", "{out}");
}
