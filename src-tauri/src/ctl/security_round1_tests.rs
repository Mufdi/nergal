use serde_json::{Value, json};

use super::fake_host::session_row;
use super::sessions_layout_support::*;
use crate::agents::AgentId;

fn world(control: crate::config::AgentControlConfig) -> SlEnv {
    let sl = SlEnv::new(control);
    sl.git_workspace("W1");
    sl.session("S1", "W1", "caller");
    sl.session("S2", "W1", "target");
    sl.make_live("S2", AgentId::claude_code());
    sl.env.ctx.agents.set_permission_mode("S2", "default");
    sl
}

async fn send(sl: &SlEnv, text: &str) -> Value {
    sl.run(
        &session_caller("S1"),
        "session.send",
        json!({"session_id": "S2", "text": text}),
    )
    .await
}

fn why(sl: &SlEnv) -> String {
    sl.prompt_json(0)["why"]
        .as_str()
        .unwrap_or_default()
        .to_string()
}

#[tokio::test]
async fn a_text_that_starts_like_a_command_asks_even_for_an_ordinary_target() {
    for text in [
        "!rm -rf build",
        "/rename pwned",
        "# remember this",
        "  \n !ls",
    ] {
        let sl = world(ON);

        send(&sl, text).await;

        assert_eq!(sl.fake().confirm_prompts().len(), 1, "{text:?} did not ask");
        assert!(
            why(&sl).contains("runs it as a command"),
            "{text:?}: {}",
            why(&sl)
        );
    }
}

#[tokio::test]
async fn an_ordinary_text_to_an_ordinary_target_does_not_ask() {
    let sl = world(ON);

    let out = send(&sl, "run the parser tests! then / or # later").await;

    assert_eq!(out["ok"], true, "{out}");
    assert!(sl.fake().confirm_prompts().is_empty());
}

#[tokio::test]
async fn free_mode_runs_a_command_like_text_without_a_dialog() {
    let sl = world(FREE);

    let out = send(&sl, "!ls").await;

    assert_eq!(out["ok"], true, "{out}");
    assert!(sl.fake().confirm_prompts().is_empty());
}

#[tokio::test]
async fn a_command_like_text_to_an_escalating_target_gives_both_reasons() {
    let sl = world(ON);
    sl.env
        .ctx
        .agents
        .set_permission_mode("S2", "bypassPermissions");

    send(&sl, "!ls").await;

    let text = why(&sl);
    assert!(text.contains("without approval prompts") && text.contains("runs it as a command"));
}

#[tokio::test]
async fn a_resume_message_and_a_create_prompt_with_a_command_prefix_ask() {
    let sl = world(ON);
    let row = session_row("S3", "W1", "old");
    sl.env.ctx.with_db(|db| db.create_session(&row)).unwrap();
    sl.host.script_resume(Ok(session_row("S3", "W1", "old")));
    sl.run(
        &session_caller("S1"),
        "session.resume",
        json!({"session_id": "S3", "message": "!rm -rf x"}),
    )
    .await;
    let created = world(ON);
    created
        .run(
            &session_caller("S1"),
            "session.create",
            json!({"workspace_id": "W1", "name": "docs", "prompt": "/clear"}),
        )
        .await;

    assert!(why(&sl).contains("runs it as a command"));
    assert!(why(&created).contains("runs it as a command"));
}

#[tokio::test]
async fn the_dialog_shows_the_whole_text_in_a_block_not_a_cut_of_it() {
    let sl = world(ON);
    let text = format!("!{}", "a".repeat(15_000));

    send(&sl, &text).await;

    let prompt = sl.prompt_json(0);
    let line = prompt["details"]
        .as_array()
        .unwrap()
        .iter()
        .find(|line| line["label"] == "Text")
        .expect("a Text line");
    assert_eq!(line["block"], true);
    assert_eq!(line["value"].as_str().unwrap().len(), text.len());
}

#[tokio::test]
async fn the_text_is_escaped_so_a_line_break_or_a_bidi_mark_cannot_disguise_it() {
    let sl = world(ON);

    send(&sl, "!ls\n\u{202e}echo ok").await;

    let lines = details_of(&sl.prompt_json(0));
    let shown = detail(&lines, "Text").unwrap();
    assert!(
        shown.contains("\\n") && shown.contains("\\u{202e}"),
        "{shown}"
    );
    assert!(!shown.contains('\n'));
}

#[tokio::test]
async fn the_create_dialog_lists_the_prompt_in_full() {
    let sl = world(ON);

    sl.run(
        &session_caller("S1"),
        "session.create",
        json!({"workspace_id": "W1", "name": "docs", "prompt": "/compact then more", "permission_preset": "bypass"}),
    )
    .await;

    let lines = details_of(&sl.prompt_json(0));
    assert_eq!(detail(&lines, "Prompt"), Some("/compact then more"));
}

#[tokio::test]
async fn a_text_past_the_maximum_is_refused_before_any_dialog() {
    let sl = world(ON);
    let long = "a".repeat(16_001);

    let resume = sl
        .run(
            &session_caller("S1"),
            "session.resume",
            json!({"session_id": "S2", "message": long}),
        )
        .await;
    let create = sl
        .run(
            &session_caller("S1"),
            "session.create",
            json!({"workspace_id": "W1", "name": "docs", "prompt": long}),
        )
        .await;

    assert_eq!(reason(&resume), "invalid_args", "{resume}");
    assert_eq!(reason(&create), "invalid_args", "{create}");
    assert!(sl.fake().confirm_prompts().is_empty());
}

#[tokio::test]
async fn the_session_line_shows_the_id_next_to_the_name() {
    let sl = world(ON);

    send(&sl, "!ls").await;

    let lines = details_of(&sl.prompt_json(0));
    assert_eq!(detail(&lines, "Session"), Some("target (S2)"), "{lines:?}");
}

#[tokio::test]
async fn control_bytes_in_front_cannot_hide_the_command_prefix() {
    for text in ["\u{1}!rm -rf build", "\u{1b}[!cmd", "\u{7f}\u{9b}/rename x"] {
        let sl = world(ON);

        send(&sl, text).await;

        assert_eq!(sl.fake().confirm_prompts().len(), 1, "{text:?} did not ask");
    }
}
