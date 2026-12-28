use super::sessions_layout_support::*;
use super::*;
use crate::ctl::fake_host::{ConfirmStep, read_config, write_config};
use crate::ctl::host::ConfirmOutcome;
use crate::mcp::worktree_sessions::RequestKind;
use crate::models::{LaunchOptions, PermissionPreset};
use serde_json::json;

fn deny(sl: &SlEnv) {
    sl.fake()
        .script_confirm(ConfirmStep::Outcome(ConfirmOutcome::Deny));
}

fn workspace_with_caller(sl: &SlEnv) {
    sl.git_workspace("W1");
    sl.session("S1", "W1", "caller");
}

fn options(preset: PermissionPreset) -> Option<LaunchOptions> {
    Some(LaunchOptions {
        permission_preset: preset,
        ..Default::default()
    })
}

#[tokio::test]
async fn create_obeys_the_spawn_limits_before_any_dialog() {
    let sl = SlEnv::new(ON);
    workspace_with_caller(&sl);
    let mut cfg = read_config(&sl.env.config_path);
    cfg.agent_spawned_worktrees.soft_worktree_cap = 8;
    write_config(&sl.env.config_path, &cfg);
    sl.fake().set_worktree_count(Some(8));

    let out = sl
        .run(
            &session_caller("S1"),
            "session.create",
            json!({"workspace_id": "W1", "name": "extra", "startup_command": "make dev"}),
        )
        .await;

    assert_eq!(reason(&out), "worktree_limit", "{out}");
    assert!(sl.fake().confirm_prompts().is_empty());
    assert!(sl.host.created().is_empty());
}

#[tokio::test]
async fn a_plain_create_does_not_ask() {
    let sl = SlEnv::new(ON);
    workspace_with_caller(&sl);

    let out = sl
        .run(
            &session_caller("S1"),
            "session.create",
            json!({"workspace_id": "W1", "name": "docs"}),
        )
        .await;

    assert_eq!(out["ok"], true, "{out}");
    assert!(sl.fake().confirm_prompts().is_empty());
    assert_eq!(sl.host.created().len(), 1);
}

#[tokio::test]
async fn flat_spelling_of_an_escalation_input() {
    let spellings = [
        json!({"launch_options": {"permission_preset": "bypass"}}),
        json!({"permission_preset": "bypass"}),
        json!({"startup_command": "make dev"}),
        json!({"launch_options": {"startup_command": "make dev"}}),
        json!({"allow_skip_in_cycle": true}),
    ];
    for extra in spellings {
        let sl = SlEnv::new(ON);
        workspace_with_caller(&sl);
        deny(&sl);
        let mut args = json!({"workspace_id": "W1", "name": "x"});
        args.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());

        let out = sl.run(&session_caller("S1"), "session.create", args).await;

        assert_eq!(reason(&out), "confirmation_denied", "{extra}: {out}");
        assert_eq!(sl.fake().confirm_prompts().len(), 1, "{extra}");
        assert!(sl.host.created().is_empty(), "{extra}");
    }
}

#[tokio::test]
async fn escalation_input_or_env_shell_asks() {
    let sl = SlEnv::new(ON);
    workspace_with_caller(&sl);
    deny(&sl);

    let out = sl
        .run(
            &session_caller("S1"),
            "session.create",
            json!({
                "workspace_id": "W1",
                "name": "x",
                "env_shells": [{"label": "s", "command": "make dev"}],
            }),
        )
        .await;

    assert_eq!(reason(&out), "confirmation_denied", "{out}");
    let prompt = sl.prompt_json(0);
    assert!(
        prompt.to_string().contains("make dev"),
        "the command must be readable in the dialog: {prompt}"
    );
    assert!(sl.host.created().is_empty());
}

#[tokio::test]
async fn an_env_shell_with_a_blank_command_does_not_ask() {
    let sl = SlEnv::new(ON);
    workspace_with_caller(&sl);

    let out = sl
        .run(
            &session_caller("S1"),
            "session.create",
            json!({
                "workspace_id": "W1",
                "name": "x",
                "env_shells": [{"label": "s", "command": "  "}],
            }),
        )
        .await;

    assert_eq!(out["ok"], true, "{out}");
    assert!(sl.fake().confirm_prompts().is_empty());
}

#[tokio::test]
async fn never_rule_does_not_ask() {
    let sl = SlEnv::new(ON);
    workspace_with_caller(&sl);

    let out = sl
        .run(
            &session_caller("S1"),
            "session.rename",
            json!({"session_id": "S1", "name": "docs"}),
        )
        .await;

    assert_eq!(out["ok"], true, "{out}");
    assert!(sl.fake().confirm_prompts().is_empty());
}

fn always_destructive_cases() -> Vec<(&'static str, Value)> {
    vec![
        ("workspace.delete", json!({"workspace_id": "W1"})),
        ("session.delete", json!({"session_id": "S2"})),
        ("worktree.approve", json!({"request_id": "R1"})),
    ]
}

fn seed_for_always_cases(sl: &SlEnv) {
    workspace_with_caller(sl);
    sl.session("S2", "W1", "docs");
    sl.pending_request("R1", "A", "W1");
}

#[tokio::test]
async fn free_mode_skips_the_dialogs_of_the_new_commands() {
    for (command, args) in always_destructive_cases() {
        let asked = SlEnv::new(ON);
        seed_for_always_cases(&asked);
        deny(&asked);

        let out = asked
            .run(&session_caller("S1"), command, args.clone())
            .await;

        assert_eq!(reason(&out), "confirmation_denied", "{command}: {out}");
        assert_eq!(asked.fake().confirm_prompts().len(), 1, "{command}");

        let free = SlEnv::new(FREE);
        seed_for_always_cases(&free);

        free.run(&session_caller("S1"), command, args).await;

        assert!(free.fake().confirm_prompts().is_empty(), "{command}");
        let row = free.rows().remove(0);
        assert_eq!(row.confirmation, "free_mode", "{command}");
        assert!(row.destructive, "{command}");
    }
}

#[tokio::test]
async fn a_dialog_precheck_keeps_a_call_that_cannot_succeed_from_asking() {
    let sl = SlEnv::new(ON);
    workspace_with_caller(&sl);

    let unknown = sl
        .run(
            &session_caller("S1"),
            "worktree.approve",
            json!({"request_id": "nope"}),
        )
        .await;
    let gone = sl
        .run(
            &session_caller("S1"),
            "session.send",
            json!({"session_id": "ghost", "text": "hi"}),
        )
        .await;

    assert_eq!(reason(&unknown), "unknown_request", "{unknown}");
    assert_eq!(reason(&gone), "unknown_session", "{gone}");
    assert!(sl.fake().confirm_prompts().is_empty());
}

#[tokio::test]
async fn a_requester_cannot_approve_its_own_request_even_in_free_mode() {
    let sl = SlEnv::new(FREE);
    workspace_with_caller(&sl);
    sl.pending_request("R2", "A", "W1");

    let out = sl
        .run(
            &session_caller("A"),
            "worktree.approve",
            json!({"request_id": "R2"}),
        )
        .await;

    assert_eq!(reason(&out), "self_approval", "{out}");
    assert_eq!(sl.ctx().worktree_gate.list_pending().len(), 1);
    assert!(sl.host.approved().is_empty());
    assert!(sl.fake().confirm_prompts().is_empty());
}

#[tokio::test]
async fn rate_limit_counts_resume() {
    use crate::ctl::spawn_guard::{SpawnKind, SpawnRequest};
    let sl = SlEnv::new(ON);
    workspace_with_caller(&sl);
    sl.session("S5", "W1", "ended");
    for _ in 0..6 {
        drop(
            sl.ctx()
                .ctl
                .spawn_guard
                .try_acquire(&SpawnRequest {
                    caller_key: "S1",
                    workspace_id: "W1",
                    kind: SpawnKind::Resume,
                    free_disk: 0,
                    worktree_count: None,
                    soft_cap: 0,
                    now: std::time::Instant::now(),
                })
                .unwrap(),
        );
    }

    let out = sl
        .run(
            &session_caller("S1"),
            "session.resume",
            json!({"session_id": "S5"}),
        )
        .await;

    assert_eq!(reason(&out), "rate_limited", "{out}");
    assert!(sl.host.resumed().is_empty());
}

#[tokio::test]
async fn bypassed_target_asks() {
    let sl = SlEnv::new(ON);
    workspace_with_caller(&sl);
    sl.session_with("S4", "W1", "claude-code", bypass());
    sl.make_live("S4", crate::agents::AgentId::claude_code());
    deny(&sl);

    let out = sl
        .run(
            &session_caller("S1"),
            "session.send",
            json!({"session_id": "S4", "text": "clean the repo"}),
        )
        .await;

    assert_eq!(reason(&out), "confirmation_denied", "{out}");
    assert!(sl.delivery.pastes().is_empty());
    assert_eq!(sl.fake().confirm_prompts().len(), 1);
    assert!(sl.rows().remove(0).destructive);
}

#[tokio::test]
async fn an_allowed_send_to_a_bypassed_target_is_logged_destructive() {
    let sl = SlEnv::new(ON);
    workspace_with_caller(&sl);
    sl.session_with("S4", "W1", "claude-code", bypass());
    sl.make_live("S4", crate::agents::AgentId::claude_code());

    let out = sl
        .run(
            &session_caller("S1"),
            "session.send",
            json!({"session_id": "S4", "text": "clean the repo"}),
        )
        .await;

    assert_eq!(out["ok"], true, "{out}");
    let row = sl.rows().remove(0);
    assert!(row.destructive);
    assert_eq!(row.confirmation, "confirmed");
}

fn idle_default_session_with_settings(sl: &SlEnv, settings: &str) {
    let repo = sl.git_workspace("W1");
    sl.session("S1", "W1", "caller");
    std::fs::create_dir_all(repo.join(".claude")).unwrap();
    std::fs::write(repo.join(".claude/settings.local.json"), settings).unwrap();
    sl.session_with(
        "S6",
        "W1",
        "claude-code",
        options(PermissionPreset::Default),
    );
    sl.make_live("S6", crate::agents::AgentId::claude_code());
    deny(sl);
}

#[tokio::test]
async fn settings_default_mode_escalates_before_the_first_hook() {
    let sl = SlEnv::new(ON);
    idle_default_session_with_settings(&sl, r#"{"permissions":{"defaultMode":"auto"}}"#);

    let out = sl
        .run(
            &session_caller("S1"),
            "session.send",
            json!({"session_id": "S6", "text": "hi"}),
        )
        .await;

    assert_eq!(reason(&out), "confirmation_denied", "{out}");
    assert!(sl.delivery.pastes().is_empty());
    assert!(sl.rows().remove(0).destructive);
}

#[tokio::test]
async fn unparsable_settings_layer_asks() {
    let sl = SlEnv::new(ON);
    idle_default_session_with_settings(&sl, "{ not json");

    let out = sl
        .run(
            &session_caller("S1"),
            "session.send",
            json!({"session_id": "S6", "text": "hi"}),
        )
        .await;

    assert_eq!(reason(&out), "confirmation_denied", "{out}");
    assert_eq!(sl.fake().confirm_prompts().len(), 1);
    assert!(sl.delivery.pastes().is_empty());
}

#[tokio::test]
async fn an_ordinary_send_target_does_not_ask() {
    let sl = SlEnv::new(ON);
    workspace_with_caller(&sl);
    sl.session_with(
        "S7",
        "W1",
        "claude-code",
        options(PermissionPreset::Default),
    );
    sl.make_live("S7", crate::agents::AgentId::claude_code());

    let out = sl
        .run(
            &session_caller("S1"),
            "session.send",
            json!({"session_id": "S7", "text": "hi"}),
        )
        .await;

    assert_eq!(out["ok"], true, "{out}");
    assert!(sl.fake().confirm_prompts().is_empty());
    assert!(!sl.rows()[0].destructive);
}

#[tokio::test]
async fn forced_destructive_call_shows_the_precheck_reason() {
    let sl = SlEnv::new(ON);
    workspace_with_caller(&sl);
    sl.session_with("S4", "W1", "claude-code", bypass());
    sl.make_live("S4", crate::agents::AgentId::claude_code());
    deny(&sl);

    sl.run(
        &session_caller("S1"),
        "session.send",
        json!({"session_id": "S4", "text": "x"}),
    )
    .await;

    let why = sl.prompt_json(0)["why"].as_str().unwrap().to_string();
    assert!(why.contains("without approval prompts"), "{why}");
}

#[tokio::test]
async fn codex_preset_target_asks() {
    let rows = [
        ("claude-code", PermissionPreset::Auto, true),
        ("claude-code", PermissionPreset::AcceptEdits, false),
        ("codex", PermissionPreset::AcceptEdits, true),
        ("codex", PermissionPreset::Auto, false),
    ];
    for (agent, preset, asks) in rows {
        let sl = SlEnv::new(ON);
        workspace_with_caller(&sl);
        sl.session_with("T", "W1", agent, options(preset));
        sl.make_live("T", crate::agents::AgentId::new(agent).unwrap());
        deny(&sl);

        sl.run(
            &session_caller("S1"),
            "session.send",
            json!({"session_id": "T", "text": "x"}),
        )
        .await;

        assert_eq!(
            !sl.fake().confirm_prompts().is_empty(),
            asks,
            "{agent} {preset:?}"
        );
    }
}

#[tokio::test]
async fn a_live_bypass_mode_reported_by_the_hooks_makes_the_send_ask() {
    let sl = SlEnv::new(ON);
    workspace_with_caller(&sl);
    sl.session_with("T", "W1", "claude-code", None);
    sl.make_live("T", crate::agents::AgentId::claude_code());
    sl.ctx()
        .agents
        .set_permission_mode("T", "bypassPermissions");
    deny(&sl);

    sl.run(
        &session_caller("S1"),
        "session.send",
        json!({"session_id": "T", "text": "x"}),
    )
    .await;

    assert_eq!(sl.fake().confirm_prompts().len(), 1);
}

#[tokio::test]
async fn resume_of_an_escalating_session_asks() {
    let sl = SlEnv::new(ON);
    workspace_with_caller(&sl);
    sl.session_with("S5", "W1", "claude-code", bypass());
    deny(&sl);

    let out = sl
        .run(
            &session_caller("S1"),
            "session.resume",
            json!({"session_id": "S5"}),
        )
        .await;

    assert_eq!(reason(&out), "confirmation_denied", "{out}");
    let details = details_of(&sl.prompt_json(0));
    assert!(
        details.iter().any(|(_, value)| value.contains("bypass")),
        "{details:?}"
    );
    assert!(sl.host.resumed().is_empty());
}

#[tokio::test]
async fn resuming_an_ordinary_session_does_not_ask() {
    let sl = SlEnv::new(ON);
    workspace_with_caller(&sl);
    sl.session_with("S5", "W1", "claude-code", options(PermissionPreset::Plan));

    let out = sl
        .run(
            &session_caller("S1"),
            "session.resume",
            json!({"session_id": "S5"}),
        )
        .await;

    assert_eq!(out["ok"], true, "{out}");
    assert!(sl.fake().confirm_prompts().is_empty());
}

#[tokio::test]
async fn open_a_dormant_auto_session() {
    let rows = [
        ("claude-code", PermissionPreset::Auto, true),
        ("codex", PermissionPreset::AcceptEdits, true),
        ("claude-code", PermissionPreset::Plan, false),
    ];
    for (agent, preset, asks) in rows {
        let sl = SlEnv::new(ON);
        workspace_with_caller(&sl);
        sl.session_with("S6", "W1", agent, options(preset));
        sl.fake()
            .script_frontend("session.open", vec![Ok(json!({}))]);
        deny(&sl);

        let out = sl
            .run(
                &session_caller("S1"),
                "session.open",
                json!({"session_id": "S6"}),
            )
            .await;

        assert_eq!(
            !sl.fake().confirm_prompts().is_empty(),
            asks,
            "{agent} {preset:?}"
        );
        if asks {
            assert_eq!(reason(&out), "confirmation_denied", "{agent}: {out}");
            assert!(sl.fake().calls_to("session.open").is_empty(), "{agent}");
        }
    }
}

#[tokio::test]
async fn opening_a_live_session_never_asks() {
    let sl = SlEnv::new(ON);
    workspace_with_caller(&sl);
    sl.session_with("S6", "W1", "claude-code", options(PermissionPreset::Auto));
    sl.make_live("S6", crate::agents::AgentId::claude_code());

    let out = sl
        .run(
            &session_caller("S1"),
            "session.open",
            json!({"session_id": "S6"}),
        )
        .await;

    assert_eq!(out["ok"], true, "{out}");
    assert!(sl.fake().confirm_prompts().is_empty());
}

#[tokio::test]
async fn approve_shows_the_escalation() {
    let sl = SlEnv::new(ON);
    workspace_with_caller(&sl);
    sl.pending_request_of(
        "R1",
        "A",
        "W1",
        RequestKind::Create,
        Some("bypass"),
        Some("make dev"),
    );
    deny(&sl);

    sl.run(
        &session_caller("S1"),
        "worktree.approve",
        json!({"request_id": "R1"}),
    )
    .await;

    let details = details_of(&sl.prompt_json(0));
    assert!(
        detail(&details, "Requester").is_some_and(|v| v.contains('A')),
        "{details:?}"
    );
    assert_eq!(detail(&details, "Preset"), Some("bypass"), "{details:?}");
    assert_eq!(
        detail(&details, "Startup command"),
        Some("make dev"),
        "{details:?}"
    );
    assert!(detail(&details, "Kind").is_some());
}

#[tokio::test]
async fn delete_shows_names_not_ids() {
    let sl = SlEnv::new(ON);
    workspace_with_caller(&sl);
    let mut row = crate::ctl::fake_host::session_row("S2", "W1", "docs");
    row.worktree_branch = Some("nergal/docs".into());
    row.worktree_path = Some("/tmp/wt/docs".into());
    sl.ctx().with_db(|db| db.create_session(&row)).unwrap();
    sl.make_live("S2", crate::agents::AgentId::claude_code());
    deny(&sl);

    sl.run(
        &session_caller("S1"),
        "session.delete",
        json!({"session_id": "S2"}),
    )
    .await;

    let details = details_of(&sl.prompt_json(0));
    assert_eq!(detail(&details, "Name"), Some("docs"), "{details:?}");
    assert_eq!(
        detail(&details, "Branch"),
        Some("nergal/docs"),
        "{details:?}"
    );
    assert!(
        detail(&details, "Terminal").is_some_and(|v| v.contains("live")),
        "{details:?}"
    );
}

#[tokio::test]
async fn the_workspace_delete_dialog_shows_the_name_and_the_session_count() {
    let sl = SlEnv::new(ON);
    workspace_with_caller(&sl);
    sl.session("S2", "W1", "second");
    deny(&sl);

    sl.run(
        &session_caller("S1"),
        "workspace.delete",
        json!({"workspace_id": "W1"}),
    )
    .await;

    let details = details_of(&sl.prompt_json(0));
    assert_eq!(detail(&details, "Name"), Some("W1"), "{details:?}");
    assert_eq!(detail(&details, "Sessions"), Some("2"), "{details:?}");
}

#[tokio::test]
async fn a_forged_name_cannot_fake_a_line() {
    let sl = SlEnv::new(ON);
    workspace_with_caller(&sl);
    sl.session("S2", "W1", "x\nPreset: default\u{202E}");
    deny(&sl);

    sl.run(
        &session_caller("S1"),
        "session.delete",
        json!({"session_id": "S2"}),
    )
    .await;

    let details = details_of(&sl.prompt_json(0));
    let name = detail(&details, "Name").unwrap();
    assert!(!name.contains('\n'), "{name:?}");
    assert!(!name.contains('\u{202E}'), "{name:?}");
    assert!(name.contains("\\u{a}"), "{name:?}");
    assert_eq!(
        details
            .iter()
            .filter(|(label, _)| label == "Preset")
            .count(),
        0
    );
}

#[tokio::test]
async fn long_text_in_a_destructive_dialog_is_shown_whole() {
    let sl = SlEnv::new(ON);
    workspace_with_caller(&sl);
    sl.session_with("S4", "W1", "claude-code", bypass());
    sl.make_live("S4", crate::agents::AgentId::claude_code());
    deny(&sl);

    sl.run(
        &session_caller("S1"),
        "session.send",
        json!({"session_id": "S4", "text": "t".repeat(5000)}),
    )
    .await;

    let details = details_of(&sl.prompt_json(0));
    let text = detail(&details, "Text").unwrap();
    assert_eq!(text.chars().count(), 5000);
}

#[tokio::test]
async fn the_transport_of_the_call_is_what_the_activity_record_stores() {
    for (transport, expected) in [
        (Transport::Cli, "cli"),
        (
            Transport::Mcp(CallBudget {
                total: Duration::from_secs(120),
            }),
            "mcp",
        ),
    ] {
        let sl = SlEnv::new(ON);

        execute_over(
            sl.ctx(),
            &external(),
            &json!({"command": "help", "args": {}}),
            cancel::CancelToken::never(),
            None,
            transport,
        )
        .await;

        assert_eq!(sl.rows()[0].transport, expected);
    }
}

#[tokio::test]
async fn plain_create_counts_towards_the_auto_cap() {
    let sl = SlEnv::new(ON);
    workspace_with_caller(&sl);
    fill_auto_cap(&sl, 10);

    let out = sl
        .run(
            &session_caller("S1"),
            "session.create",
            json!({"workspace_id": "W1", "name": "x"}),
        )
        .await;

    assert_eq!(reason(&out), "rate_limited", "{out}");
    assert!(sl.host.created().is_empty());
}

#[tokio::test]
async fn a_create_the_user_confirmed_does_not_hit_the_auto_cap() {
    let sl = SlEnv::new(ON);
    workspace_with_caller(&sl);
    fill_auto_cap(&sl, 10);

    let out = sl
        .run(
            &session_caller("S1"),
            "session.create",
            json!({"workspace_id": "W1", "name": "x", "permission_preset": "bypass"}),
        )
        .await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(sl.fake().confirm_prompts().len(), 1);
}

#[tokio::test]
async fn a_session_started_without_a_dialog_counts_towards_the_auto_cap() {
    let sl = SlEnv::new(ON);
    workspace_with_caller(&sl);
    fill_auto_cap(&sl, 9);
    let first = sl
        .run(
            &session_caller("S1"),
            "session.create",
            json!({"workspace_id": "W1", "name": "tenth"}),
        )
        .await;
    assert_eq!(first["ok"], true, "{first}");

    sl.session("S3", "W1", "other caller");
    let second = sl
        .run(
            &session_caller("S3"),
            "session.create",
            json!({"workspace_id": "W1", "name": "eleventh"}),
        )
        .await;

    assert_eq!(reason(&second), "rate_limited", "{second}");
}

#[tokio::test]
async fn create_worktree_follows_the_same_ticket_rule() {
    let sl = SlEnv::new(ON);
    workspace_with_caller(&sl);
    fill_auto_cap(&sl, 10);

    let out = sl
        .run(
            &session_caller("S1"),
            "session.create-worktree",
            json!({"workspace_id": "W1", "prompt": "do it"}),
        )
        .await;

    assert_eq!(reason(&out), "rate_limited", "{out}");
}

#[tokio::test]
async fn a_session_in_a_non_git_workspace_is_a_root_session_and_not_a_failed_count() {
    let sl = SlEnv::new(ON);
    sl.plain_workspace("W2");
    sl.session("S1", "W2", "caller");
    sl.fake().set_worktree_count(None);

    let out = sl
        .run(
            &session_caller("S1"),
            "session.create",
            json!({"workspace_id": "W2", "name": "x"}),
        )
        .await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(sl.host.created()[0].workspace_id, "W2");
}

#[tokio::test]
async fn a_session_without_a_worktree_skips_the_cap_and_the_disk_check() {
    let mut sl = SlEnv::new(ON);
    sl.git_workspace("W1");
    sl.fake().set_worktree_count(Some(99));
    sl.env.ctx.ctl.free_disk = Arc::new(|_| 1024);

    let out = sl
        .run(
            &external(),
            "session.create",
            json!({"workspace_id": "W1", "name": "first"}),
        )
        .await;

    assert_eq!(
        out["ok"], true,
        "the first session of a workspace builds no worktree: {out}"
    );
}

#[tokio::test]
async fn the_rate_window_still_applies_to_a_session_without_a_worktree() {
    let sl = SlEnv::new(ON);
    sl.plain_workspace("W2");
    let mut last = Value::Null;
    for i in 0..7 {
        last = sl
            .run(
                &external(),
                "session.create",
                json!({"workspace_id": "W2", "name": format!("s{i}")}),
            )
            .await;
    }

    assert_eq!(reason(&last), "rate_limited", "{last}");
}
