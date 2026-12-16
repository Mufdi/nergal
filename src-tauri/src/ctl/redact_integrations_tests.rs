use std::path::Path;

use serde_json::{Value, json};

use super::{
    args_summary, confirm_args, confirm_args_for, looks_secret, mask_secret_leaves, mask_text,
};
use crate::ctl::commands::git_files_support::{FREE, ON, caller};
use crate::ctl::commands::integrations;
use crate::ctl::commands::integrations::support::Ig;

const HOME: &str = "/srv/nergal-test-home";

#[test]
fn the_dialog_masks_the_key() {
    let text = confirm_args_for("summary.set-api-key", &json!({"api_key": "sk-example-123"}));

    assert!(!text.contains("sk-example-123"), "{text}");
    assert!(text.contains("***"), "{text}");
}

#[test]
fn the_one_argument_formatter_keeps_its_behavior() {
    let text = confirm_args(&json!({"key": "claude_binary", "value": "/tmp/x"}));

    assert!(text.contains("claude_binary"), "{text}");
    assert!(text.contains("/tmp/x"), "{text}");
}

#[test]
fn a_settings_set_dialog_shows_which_setting_changes() {
    let text = confirm_args_for(
        "settings.set",
        &json!({"key": "claude_binary", "value": "/tmp/x"}),
    );

    assert!(text.contains("claude_binary"), "{text}");
    assert!(text.contains("/tmp/x"), "{text}");
}

#[test]
fn a_secret_named_setting_keeps_its_key_visible_and_masks_only_the_value() {
    let text = confirm_args_for(
        "settings.set",
        &json!({"key": "webhook_secret", "value": "s3cr3t"}),
    );

    assert!(text.contains("webhook_secret"), "{text}");
    assert!(!text.contains("s3cr3t"), "{text}");
    assert!(text.contains("***"), "{text}");
}

#[test]
fn the_dialog_and_the_log_agree_on_which_names_are_secret() {
    for name in [
        "api_key",
        "access_token",
        "client_secret",
        "db_password",
        "key",
    ] {
        let args = json!({name: "hunter2-value"});
        let logged = args_summary("summary.set", &args);
        let dialog = confirm_args_for("summary.set", &args);

        assert_eq!(
            logged.contains("hunter2-value"),
            dialog.contains("hunter2-value"),
            "{name}: log `{logged}` against dialog `{dialog}`"
        );
        assert!(!logged.contains("hunter2-value"), "{name}: {logged}");
    }
    assert!(!looks_secret("api_base_url"));
    assert!(looks_secret("webhook.secret"));
}

#[test]
fn a_whole_text_argument_is_a_length_placeholder_in_the_dialog_body() {
    for (command, field) in [
        ("linear.comment", "text"),
        ("linear.close-out", "comment"),
        ("linear.vault-write", "body"),
        ("scratchpad.write", "content"),
    ] {
        let text = "zq".repeat(4_500);
        let shown = confirm_args_for(command, &json!({field: text, "issue": "FRI-1"}));

        assert!(!shown.contains(&"zq".repeat(20)), "{command}: {shown}");
        assert!(
            shown.contains("9000"),
            "{command} names the length: {shown}"
        );
        assert!(shown.contains("FRI-1"), "{command}: {shown}");
    }
}

#[test]
fn settings_leaves_with_a_secret_name_are_masked() {
    let tree = json!({
        "panel_glow": true,
        "webhook_secret": "s3cr3t",
        "summary": {"api_token": "tok-abc", "backend": "off"},
    });

    let masked = mask_secret_leaves(&tree);

    assert_eq!(masked["webhook_secret"], "***");
    assert_eq!(masked["summary"]["api_token"], "***");
    assert_eq!(masked["summary"]["backend"], "off");
    assert_eq!(masked["panel_glow"], true);
}

fn leaf_names(prefix: &str, value: &Value, out: &mut Vec<String>) {
    match value {
        Value::Object(map) if !map.is_empty() => {
            for (key, child) in map {
                leaf_names(&format!("{prefix}.{key}"), child, out);
            }
        }
        _ => out.push(prefix.to_string()),
    }
}

#[test]
fn the_default_config_has_no_secret_looking_leaf() {
    let mut leaves = Vec::new();
    leaf_names(
        "",
        &serde_json::to_value(crate::config::Config::default()).unwrap(),
        &mut leaves,
    );

    let secret: Vec<&String> = leaves
        .iter()
        .filter(|leaf| leaf.split('.').any(looks_secret))
        .collect();

    assert!(leaves.len() > 20);
    assert!(
        secret.is_empty(),
        "a config field with a secret-looking name needs a decision: {secret:?}"
    );
}

#[test]
fn mask_text_turns_the_home_directory_into_a_tilde() {
    let masked = mask_text(&format!("opened {HOME}/work and {HOME}"), Path::new(HOME));

    assert!(masked.contains("~/work"), "{masked}");
    assert!(!masked.contains(HOME), "{masked}");
}

#[test]
fn mask_text_masks_every_shape() {
    for line in [
        "auth token=abc123 ok",
        "token: abc123",
        r#"{"api_key":"abc123"}"#,
        "Authorization: Bearer abc123",
        "key lin_api_abc123def seen",
        "key sk-abc123def seen",
        "key ghp_abc123def seen",
        "key github_pat_abc123def seen",
    ] {
        let masked = mask_text(line, Path::new(HOME));

        assert!(!masked.contains("abc123"), "`{line}` became `{masked}`");
    }
    assert!(mask_text("auth token=abc123 ok", Path::new(HOME)).contains("token=***"));
}

fn long(count: usize) -> String {
    "y".repeat(count)
}

#[tokio::test]
async fn a_long_comment_is_shown_whole_in_the_dialog_payload() {
    let ig = Ig::new(ON);
    ig.seed_team_with_states("t1", &[("s1", "Done")]);
    ig.seed_issue("t1", "i1", "FRI-1");
    ig.gf.workspace("W1");
    ig.gf.session("S1", "W1");
    ig.gf.deny();
    let text = long(9_000);

    ig.run(
        &caller("S1"),
        "linear.comment",
        json!({"issue": "FRI-1", "text": text}),
    )
    .await;

    let prompts = ig.gf.host().confirm_prompts();
    assert_eq!(prompts.len(), 1);
    let block = prompts[0]
        .details
        .iter()
        .find(|line| line.block)
        .expect("a block detail line");
    assert_eq!(block.value.chars().count(), 9_000);
    assert!(
        !prompts[0].args_pretty.contains(&long(50)),
        "{}",
        prompts[0].args_pretty
    );
    assert!(ig.fake.linear.posted().is_empty());
}

#[tokio::test]
async fn an_oversized_text_is_refused_before_any_dialog_in_both_modes() {
    for control in [ON, FREE] {
        let ig = Ig::new(control);
        ig.seed_team_with_states("t1", &[("s1", "Done")]);
        ig.seed_issue("t1", "i1", "FRI-1");
        ig.gf.workspace("W1");
        ig.gf.session("S1", "W1");
        ig.bind_issue("S1", "i1");
        let over = long(20_001);

        let calls = [
            ("linear.comment", json!({"issue": "FRI-1", "text": over})),
            (
                "linear.close-out",
                json!({"session_id": "S1", "issue": "FRI-1", "comment": over}),
            ),
            (
                "linear.vault-write",
                json!({"workspace_id": "W1", "project_dir": "Alpha", "issue": "FRI-1", "body": over, "expected_hash": "h"}),
            ),
            (
                "scratchpad.write",
                json!({"tab_id": "t1", "content": over, "mode": "replace"}),
            ),
        ];
        for (command, args) in calls {
            let out = ig.run(&caller("S1"), command, args).await;

            assert_eq!(out["error"]["reason"], "invalid_args", "{command}: {out}");
            assert_eq!(ig.gf.prompts(), 0, "{command}");
        }
    }
}

#[test]
fn the_character_cap_counts_characters_and_refuses_blank_text() {
    let accents = "é".repeat(20_000);

    assert!(
        integrations::check_args(
            "linear.comment",
            &json!({"issue": "FRI-1", "text": accents})
        )
        .is_ok()
    );
    let over = integrations::check_args(
        "linear.comment",
        &json!({"issue": "FRI-1", "text": long(20_001)}),
    )
    .unwrap_err();
    assert_eq!(over.reason, "invalid_args");
    let blank =
        integrations::check_args("linear.comment", &json!({"issue": "FRI-1", "text": "   "}))
            .unwrap_err();
    assert_eq!(blank.reason, "invalid_args");
}
