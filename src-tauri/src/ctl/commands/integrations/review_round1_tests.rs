use serde_json::{Value, json};

use super::ports::{AppPort, CheckedAsset};
use super::support::{Ig, script_release};
use crate::ctl::commands::git_files_support::{FREE, ON, caller, reason};
use crate::ctl::fake_host::{ConfirmStep, read_config, write_config};
use crate::ctl::host::ConfirmOutcome;

const ASSET: &str = "Nergal_0.6.0_amd64.deb";

async fn rebind(ig: &Ig, action: &str, keys: &str) -> Value {
    ig.gf.host().script_frontend(
        "keymap.set",
        vec![Ok(json!({"action": action, "keys": keys}))],
    );
    ig.run(
        &caller("S1"),
        "keymap.set",
        json!({"action": action, "keys": keys}),
    )
    .await
}

#[tokio::test]
async fn rebinding_a_guarded_action_asks() {
    let ig = Ig::new(ON);
    ig.gf.deny();

    let out = rebind(&ig, "push-session", "ctrl+alt+y").await;

    assert_eq!(reason(&out), "confirmation_denied", "{out}");
    assert_eq!(ig.gf.prompts(), 1);
    assert!(ig.gf.host().calls_to("keymap.set").is_empty());
    let prompt = ig.gf.host().confirm_prompts().remove(0);
    assert_eq!(prompt.command, "keymap.set");
    assert!(prompt.args_pretty.contains("push-session"), "{prompt:?}");
    assert!(prompt.args_pretty.contains("ctrl+alt+y"), "{prompt:?}");
}

#[tokio::test]
async fn rebinding_a_guarded_action_runs_after_allow() {
    let ig = Ig::new(ON);
    ig.gf.allow();

    let out = rebind(&ig, "complete-merge", "ctrl+alt+y").await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(ig.gf.host().calls_to("keymap.set").len(), 1);
}

#[tokio::test]
async fn rebinding_a_harmless_action_does_not_ask() {
    let ig = Ig::new(ON);

    let out = rebind(&ig, "open-git", "ctrl+alt+y").await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(ig.gf.prompts(), 0);
}

#[tokio::test]
async fn rebinding_a_guarded_action_in_free_mode_does_not_ask() {
    let ig = Ig::new(FREE);

    let out = rebind(&ig, "clear-completed-tasks", "ctrl+alt+y").await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(ig.gf.prompts(), 0);
}

async fn reset(ig: &Ig, action: &str) -> Value {
    ig.gf
        .host()
        .script_frontend("keymap.reset", vec![Ok(json!({"action": action}))]);
    ig.run(&caller("S1"), "keymap.reset", json!({"action": action}))
        .await
}

#[tokio::test]
async fn reset_of_a_protected_action_asks() {
    let ig = Ig::new(ON);
    ig.gf.deny();

    let out = reset(&ig, "push-session").await;

    assert_eq!(reason(&out), "confirmation_denied", "{out}");
    assert_eq!(ig.gf.prompts(), 1);
    assert!(ig.gf.host().calls_to("keymap.reset").is_empty());
}

#[tokio::test]
async fn reset_of_a_harmless_action_does_not_ask() {
    let ig = Ig::new(ON);

    let out = reset(&ig, "open-git").await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(ig.gf.prompts(), 0);
}

#[tokio::test]
async fn rebinding_browser_agent_stop_asks() {
    let ig = Ig::new(ON);
    ig.gf.deny();

    let out = rebind(&ig, "browser-agent-stop", "ctrl+alt+y").await;

    assert_eq!(reason(&out), "confirmation_denied", "{out}");
    assert_eq!(ig.gf.prompts(), 1);
}

#[tokio::test]
async fn an_invalid_value_shows_no_dialog() {
    let ig = Ig::new(ON);

    let out = ig
        .run(
            &caller("S1"),
            "settings.set",
            json!({"key": "cross_session.max_hops", "value": 500}),
        )
        .await;

    assert_eq!(reason(&out), "invalid_args", "{out}");
    assert_eq!(ig.gf.prompts(), 0, "the user was asked to approve nothing");
}

#[tokio::test]
async fn a_refused_setting_does_not_consume_the_destructive_cooldown() {
    let ig = Ig::new(ON);
    ig.run(
        &caller("S1"),
        "settings.set",
        json!({"key": "cross_session.max_hops", "value": 500}),
    )
    .await;
    ig.gf.allow();

    let valid = ig
        .run(
            &caller("S1"),
            "settings.set",
            json!({"key": "cross_session.max_hops", "value": 5}),
        )
        .await;

    assert_eq!(valid["ok"], true, "{valid}");
    assert_eq!(ig.gf.prompts(), 1);
}

#[tokio::test]
async fn a_malformed_default_agent_resolves_to_the_launcher_s_agent() {
    let ig = Ig::new(ON);
    let mut cfg = read_config(&ig.gf.env.config_path);
    cfg.default_agent = Some("Claude-Code".into());
    write_config(&ig.gf.env.config_path, &cfg);

    let out = ig
        .run(
            &caller("S1"),
            "agent.resolve",
            json!({"project_path": "/work/app"}),
        )
        .await;

    assert_eq!(out["result"]["agent"], "claude-code", "{out}");
}

#[tokio::test]
async fn a_relative_project_path_is_refused() {
    let ig = Ig::new(ON);

    let out = ig
        .run(
            &caller("S1"),
            "agent.override-set",
            json!({"project_path": "app", "agent": "codex"}),
        )
        .await;

    assert_eq!(reason(&out), "path_not_absolute", "{out}");
    assert!(
        read_config(&ig.gf.env.config_path)
            .agent_overrides
            .is_empty()
    );
}

async fn checked() -> Ig {
    let ig = Ig::new(ON);
    script_release(&ig.fake, &[ASSET]);
    let out = ig.run(&caller("S1"), "updater.check", json!({})).await;
    assert_eq!(out["ok"], true, "{out}");
    ig
}

#[tokio::test]
async fn a_replaced_asset_is_not_downloaded() {
    let ig = checked().await;
    let app = ig.fake.app.clone();
    ig.gf.script(ConfirmStep::Do(
        Box::new(move || {
            app.remember_assets(vec![CheckedAsset {
                name: ASSET.to_string(),
                url: format!("https://github.com/example-org/other/releases/download/v9/{ASSET}"),
                size: 99,
            }]);
        }),
        ConfirmOutcome::Allow,
    ));
    let requests = ig.fake.http.requested();

    let out = ig
        .run(&caller("S1"), "updater.download", json!({"asset": ASSET}))
        .await;

    assert_eq!(reason(&out), "target_changed", "{out}");
    assert_eq!(ig.fake.http.requested(), requests);
    assert!(ig.fake.http.downloaded().is_empty());
}

#[test]
fn diagnostics_read_only_the_tail_of_a_large_log() {
    let dir = tempfile::tempdir().unwrap();
    let log = dir.path().join("nergal.log");
    let lines: Vec<String> = (0..4_000)
        .map(|n| format!("line-{n:05} {}", "x".repeat(40)))
        .collect();
    std::fs::write(&log, lines.join("\n")).unwrap();
    let cap = 2_000;

    let tail = crate::updater::read_log_tail_capped(&log, 150, cap);

    assert!(tail.len() as u64 <= cap, "{} bytes", tail.len());
    assert!(tail.ends_with("line-03999 xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx"));
    assert!(
        tail.lines().all(|line| line.starts_with("line-")),
        "the line cut by the byte cap must be dropped"
    );
}

#[test]
fn a_small_log_is_returned_whole_up_to_the_line_count() {
    let dir = tempfile::tempdir().unwrap();
    let log = dir.path().join("nergal.log");
    std::fs::write(&log, "a\nb\nc\nd\n").unwrap();

    assert_eq!(crate::updater::read_log_tail_capped(&log, 2, 1_000), "c\nd");
    assert_eq!(
        crate::updater::read_log_tail_capped(&log, 10, 1_000),
        "a\nb\nc\nd"
    );
}

#[tokio::test]
async fn diagnostics_of_a_huge_log_stay_bounded() {
    let ig = Ig::new(ON);
    std::fs::create_dir_all(ig.fake.paths.log.parent().unwrap()).unwrap();
    let line = format!("{}\n", "y".repeat(4_096));
    std::fs::write(&ig.fake.paths.log, line.repeat(5_000)).unwrap();

    let out = ig.run(&caller("S1"), "system.diagnostics", json!({})).await;

    assert_eq!(out["ok"], true, "{out}");
    let text = out["result"]["text"].as_str().unwrap();
    assert!(
        (text.len() as u64) < crate::updater::LOG_TAIL_MAX_BYTES,
        "{} bytes",
        text.len()
    );
}

async fn ask_then_allow(ig: &Ig, command: &str, args: Value) {
    ig.gf.host().script_frontend(command, vec![Ok(json!({}))]);
    ig.gf.deny();

    let denied = ig.run(&caller("S1"), command, args.clone()).await;

    assert_eq!(reason(&denied), "confirmation_denied", "{denied}");
    assert_eq!(ig.gf.prompts(), 1);
    assert!(ig.gf.host().calls_to(command).is_empty());

    ig.gf.allow();
    let allowed = ig.run(&caller("S1"), command, args).await;

    assert_eq!(allowed["ok"], true, "{allowed}");
    assert_eq!(ig.gf.host().calls_to(command).len(), 1);
}

#[tokio::test]
async fn reset_all_asks() {
    let ig = Ig::new(ON);

    ask_then_allow(&ig, "keymap.reset-all", json!({})).await;
}

#[tokio::test]
async fn delete_asks() {
    let ig = Ig::new(ON);

    ask_then_allow(&ig, "theme.custom-delete", json!({"id": "c1"})).await;
}

#[tokio::test]
async fn rebinding_toggle_translation_asks() {
    for command in ["keymap.set", "keymap.reset"] {
        let ig = Ig::new(ON);
        ig.gf.deny();

        let out = match command {
            "keymap.set" => rebind(&ig, "toggle-translation", "ctrl+alt+y").await,
            _ => reset(&ig, "toggle-translation").await,
        };

        assert_eq!(reason(&out), "confirmation_denied", "{command}: {out}");
        assert_eq!(ig.gf.prompts(), 1, "{command}");
        assert!(ig.gf.host().calls_to(command).is_empty(), "{command}");
        let prompt = ig.gf.host().confirm_prompts().remove(0);
        assert!(
            prompt.args_pretty.contains("toggle-translation"),
            "{prompt:?}"
        );
    }
}
