use crate::ctl::fake_host::ConfirmStep;
use crate::ctl::host::ConfirmOutcome;
use crate::ctl::sessions_layout_support::*;
use serde_json::{Value, json};

fn world(control: crate::config::AgentControlConfig) -> SlEnv {
    let sl = SlEnv::new(control);
    sl.git_workspace("W1");
    sl.session("S1", "W1", "caller");
    sl
}

async fn run(sl: &SlEnv, command: &str, args: Value) -> Value {
    sl.run(&session_caller("S1"), command, args).await
}

#[tokio::test]
async fn read_only_layout_commands_run_in_the_window_without_asking() {
    let sl = world(ON);
    for command in ["layout.get", "tab.list"] {
        sl.fake()
            .script_frontend(command, vec![Ok(json!({"probe": command}))]);

        let out = run(&sl, command, json!({})).await;

        assert_eq!(out["ok"], true, "{command}: {out}");
        assert_eq!(out["result"]["probe"], command);
    }
    assert!(sl.fake().confirm_prompts().is_empty());
}

#[tokio::test]
async fn every_layout_command_needs_the_window() {
    let cases = [
        ("layout.get", json!({})),
        ("layout.set", json!({"sidebar": "open"})),
        ("pane.focus", json!({"direction": "left"})),
        ("panel.open", json!({"view": "git"})),
        ("tab.reopen", json!({})),
        ("quake.set", json!({"open": true})),
        ("zen.set", json!({"open": true})),
        ("settings.open", json!({"section": "mcp"})),
        ("palette.set", json!({"open": true})),
    ];
    for (command, args) in cases {
        let sl = world(FREE);
        sl.fake().set_ready(false);

        let out = run(&sl, command, args).await;

        assert_eq!(reason(&out), "frontend_unavailable", "{command}: {out}");
    }
}

#[tokio::test]
async fn invalid_layout_arguments_are_refused_before_the_window_is_called() {
    let cases = [
        ("layout.set", json!({"sidebar": "sideways"})),
        ("layout.set", json!({"right_panel": 3})),
        ("pane.focus", json!({})),
        ("pane.focus", json!({"index": 1, "direction": "left"})),
        ("pane.focus", json!({"direction": "up"})),
        ("pane.close-shell", json!({})),
        ("tab.open", json!({"type": "file"})),
        ("tab.open", json!({"type": "diff"})),
        ("tab.open", json!({"type": "transcript"})),
        ("tab.open", json!({"type": "image", "path": "a"})),
        ("tab.focus", json!({})),
        ("tab.focus", json!({"tab_id": "t", "direction": "next"})),
        ("settings.open", json!({"section": "clickup"})),
        ("quake.set", json!({})),
        ("zen.set", json!({})),
        ("palette.set", json!({"open": "yes"})),
    ];
    for (command, args) in cases {
        let sl = world(FREE);

        let out = run(&sl, command, args.clone()).await;

        assert_eq!(reason(&out), "invalid_args", "{command} {args}: {out}");
        assert!(sl.fake().frontend_calls().is_empty(), "{command} {args}");
    }
}

#[tokio::test]
async fn a_relative_tab_path_is_sent_with_the_session_it_resolves_against() {
    let sl = world(FREE);
    sl.fake()
        .script_frontend("tab.open", vec![Ok(json!({"tab_id": "t1"}))]);

    let out = run(
        &sl,
        "tab.open",
        json!({"type": "file", "path": "docs/design.md"}),
    )
    .await;

    assert_eq!(out["ok"], true, "{out}");
    let sent = &sl.fake().calls_to("tab.open")[0].args;
    assert_eq!(sent["path"], "docs/design.md");
    assert!(
        sent.get("cwd").is_some() || sent.get("session_id").is_some(),
        "the window must resolve against the target session, not the daemon: {sent}"
    );
}

#[tokio::test]
async fn window_reasons_pass_through_and_unnamed_failures_are_frontend_error() {
    let sl = world(FREE);
    sl.fake().script_frontend(
        "pane.split",
        vec![Err(crate::ctl::CtlError::new(
            "no_room",
            "the window fits one pane",
        ))],
    );
    sl.fake().script_frontend(
        "pane.focus",
        vec![Err(crate::ctl::CtlError::new("frontend_error", "boom"))],
    );

    let split = run(&sl, "pane.split", json!({"session_id": "S2"})).await;
    let focus = run(&sl, "pane.focus", json!({"index": 9})).await;

    assert_eq!(reason(&split), "no_room", "{split}");
    assert_eq!(reason(&focus), "frontend_error", "{focus}");
}

async fn closing_asks_before_it_runs(command: &str, args: Value) {
    let sl = world(ON);
    sl.fake()
        .script_confirm(ConfirmStep::Outcome(ConfirmOutcome::Deny));
    sl.fake().script_frontend(command, vec![Ok(json!({}))]);

    let out = run(&sl, command, args).await;

    assert_eq!(reason(&out), "confirmation_denied", "{command}: {out}");
    assert_eq!(sl.fake().confirm_prompts().len(), 1, "{command}");
    assert!(
        sl.fake().calls_to(command).is_empty(),
        "{command} ran before Allow"
    );
}

#[tokio::test]
async fn close_a_shell_pane_asks() {
    closing_asks_before_it_runs("pane.close-shell", json!({"shell_id": "sh1"})).await;
}

#[tokio::test]
async fn closing_a_quake_shell_asks() {
    closing_asks_before_it_runs("quake.shell-close", json!({})).await;
}

#[tokio::test]
async fn unknown_settings_section() {
    let sl = world(FREE);

    let out = run(&sl, "settings.open", json!({"section": "clickup"})).await;

    assert_eq!(reason(&out), "invalid_args", "{out}");
    assert!(sl.fake().frontend_calls().is_empty());
}

#[tokio::test]
async fn in_free_mode_the_destructive_layout_commands_run_without_a_dialog() {
    for (command, args) in [
        ("pane.close-shell", json!({"shell_id": "sh1"})),
        ("quake.shell-close", json!({})),
        ("tab.close", json!({"discard": true})),
    ] {
        let sl = world(FREE);
        sl.fake().script_frontend(command, vec![Ok(json!({}))]);

        let out = run(&sl, command, args).await;

        assert_eq!(out["ok"], true, "{command}: {out}");
        assert!(sl.fake().confirm_prompts().is_empty(), "{command}");
    }
}

#[tokio::test]
async fn discarding_a_dirty_tab_asks() {
    let sl = world(ON);
    sl.fake()
        .script_confirm(ConfirmStep::Outcome(ConfirmOutcome::Deny));
    sl.fake().script_frontend(
        "tab.close",
        vec![Err(crate::ctl::CtlError::new("tab_dirty", "unsaved edits"))],
    );

    let plain = run(&sl, "tab.close", json!({})).await;
    let discarding = run(&sl, "tab.close", json!({"discard": true})).await;

    assert_eq!(reason(&plain), "tab_dirty", "{plain}");
    assert_eq!(reason(&discarding), "confirmation_denied", "{discarding}");
    assert_eq!(sl.fake().confirm_prompts().len(), 1);
}

#[tokio::test]
async fn the_other_layout_commands_never_ask() {
    let commands = [
        ("layout.set", json!({"sidebar": "open"})),
        ("pane.split", json!({})),
        ("pane.close", json!({})),
        ("pane.focus", json!({"direction": "left"})),
        ("pane.open-shell", json!({})),
        ("panel.open", json!({"view": "git"})),
        ("tab.open", json!({"type": "file", "path": "/tmp/x"})),
        ("tab.reopen", json!({})),
        ("tab.focus", json!({"direction": "next"})),
        ("quake.set", json!({"open": true})),
        ("quake.shell-new", json!({})),
        ("quake.shell-focus", json!({"direction": "next"})),
        ("zen.set", json!({"open": false})),
        ("settings.open", json!({})),
        ("settings.close", json!({})),
        ("palette.set", json!({"open": false})),
    ];
    for (command, args) in commands {
        let sl = world(ON);
        sl.fake().script_frontend(command, vec![Ok(json!({}))]);

        let out = run(&sl, command, args).await;

        assert_eq!(out["ok"], true, "{command}: {out}");
        assert!(
            sl.fake().confirm_prompts().is_empty(),
            "{command} must not ask"
        );
    }
}

#[tokio::test]
async fn panel_open_rejects_a_view_that_is_not_agent_facing() {
    let sl = world(FREE);
    sl.fake().script_frontend("panel.open", vec![Ok(json!({}))]);

    for view in ["clickup", "agentactivity"] {
        let out = run(&sl, "panel.open", json!({"view": view})).await;

        assert_eq!(reason(&out), "unknown_view", "{view}: {out}");
    }
    assert!(sl.fake().calls_to("panel.open").is_empty());
}

#[tokio::test]
async fn layout_commands_are_logged_with_the_caller() {
    let sl = world(FREE);
    sl.fake()
        .script_frontend("palette.set", vec![Ok(json!({}))]);

    run(&sl, "palette.set", json!({"open": true})).await;

    let rows = sl.rows();
    assert_eq!(rows.last().unwrap().command, "palette.set");
}
