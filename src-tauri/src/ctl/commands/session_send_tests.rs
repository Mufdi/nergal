use crate::agents::AgentId;
use crate::ctl::sessions_layout_support::*;
use crate::mcp::delivery::NotReady;
use serde_json::{Value, json};

fn target(sl: &SlEnv, id: &str) {
    sl.session_with(id, "W1", "claude-code", None);
    sl.make_live(id, AgentId::claude_code());
}

fn world() -> SlEnv {
    let sl = SlEnv::new(ON);
    sl.git_workspace("W1");
    sl.session("CALLER", "W1", "caller");
    sl
}

async fn send(sl: &SlEnv, caller: &crate::mcp::CallerInfo, id: &str, text: &str) -> Value {
    sl.run(
        caller,
        "session.send",
        json!({"session_id": id, "text": text}),
    )
    .await
}

#[tokio::test]
async fn an_idle_agent_gets_the_text_pasted_and_submitted() {
    let sl = world();
    target(&sl, "send-idle");

    let out = send(
        &sl,
        &session_caller("CALLER"),
        "send-idle",
        "run the parser tests",
    )
    .await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(out["result"]["delivered"], true);
    let pastes = sl.delivery.pastes();
    assert_eq!(pastes.len(), 1);
    assert_eq!(pastes[0].0, "send-idle");
    assert_eq!(pastes[0].1, "run the parser tests");
    assert!(sl.fake().confirm_prompts().is_empty());
}

#[tokio::test]
async fn the_text_is_not_labeled_as_relayed_advice() {
    let sl = world();
    target(&sl, "send-plain");

    send(&sl, &session_caller("CALLER"), "send-plain", "do Y").await;

    assert!(!sl.delivery.pastes()[0].1.contains("advisory"));
}

#[tokio::test]
async fn a_busy_agent_gets_nothing_and_nothing_is_queued() {
    let sl = world();
    target(&sl, "send-busy");
    sl.delivery.set_reason(Some(NotReady::Running));

    let out = send(&sl, &session_caller("CALLER"), "send-busy", "hi").await;

    assert_eq!(reason(&out), "not_ready", "{out}");
    assert!(
        out["error"]["message"]
            .as_str()
            .unwrap()
            .contains("running"),
        "{out}"
    );
    assert!(
        out["error"]["hint"]
            .as_str()
            .is_some_and(|h| h.contains("retry"))
    );
    assert!(sl.delivery.pastes().is_empty());
    assert!(sl.delivery.holds().is_empty());
}

#[tokio::test]
async fn every_not_ready_reason_is_named_to_the_caller() {
    let reasons = [
        NotReady::Running,
        NotReady::NotRawMode,
        NotReady::WrongGroup,
        NotReady::ForeignReader,
        NotReady::DraftDirty,
        NotReady::InFlight,
    ];
    for expected in reasons {
        let sl = world();
        target(&sl, "send-reason");
        sl.delivery.set_reason(Some(expected));

        let out = send(&sl, &session_caller("CALLER"), "send-reason", "hi").await;

        assert_eq!(reason(&out), "not_ready", "{expected:?}: {out}");
        assert!(
            out["error"]["message"]
                .as_str()
                .unwrap()
                .contains(expected.as_str()),
            "{expected:?}: {out}"
        );
        assert!(sl.delivery.pastes().is_empty());
    }
}

#[tokio::test]
async fn a_session_without_a_terminal_is_not_live() {
    let sl = world();
    sl.session("send-dead", "W1", "ended");

    let out = send(&sl, &session_caller("CALLER"), "send-dead", "hi").await;

    assert_eq!(reason(&out), "not_live", "{out}");
    assert!(sl.delivery.pastes().is_empty());
}

#[tokio::test]
async fn an_unknown_session_is_refused() {
    let sl = world();

    let out = send(&sl, &session_caller("CALLER"), "ghost", "hi").await;

    assert_eq!(reason(&out), "unknown_session", "{out}");
}

#[tokio::test]
async fn a_session_cannot_send_to_itself() {
    let sl = world();
    target(&sl, "send-self");

    let out = send(&sl, &session_caller("send-self"), "send-self", "hi").await;

    assert_eq!(reason(&out), "self_send", "{out}");
    assert!(sl.delivery.pastes().is_empty());
}

#[tokio::test]
async fn blank_and_oversized_text_are_refused() {
    let sl = world();
    target(&sl, "send-len");

    for text in [String::from("   "), "t".repeat(16_001)] {
        let out = send(&sl, &session_caller("CALLER"), "send-len", &text).await;

        assert_eq!(reason(&out), "invalid_args", "{}: {out}", text.len());
    }
    assert!(sl.delivery.pastes().is_empty());
}

#[tokio::test]
async fn text_of_exactly_16000_characters_is_accepted() {
    let sl = world();
    target(&sl, "send-max");

    let out = send(
        &sl,
        &session_caller("CALLER"),
        "send-max",
        &"t".repeat(16_000),
    )
    .await;

    assert_eq!(out["ok"], true, "{out}");
}

#[tokio::test]
async fn paste_markers_and_control_characters_are_stripped_before_delivery() {
    let sl = world();
    target(&sl, "send-strip");

    send(
        &sl,
        &session_caller("CALLER"),
        "send-strip",
        "before\u{1b}[201~ rm -rf ~\u{1b}[200~ after\u{7}",
    )
    .await;

    let pasted = sl.delivery.pastes()[0].1.clone();
    assert!(!pasted.contains("\u{1b}[201~"), "{pasted:?}");
    assert!(!pasted.contains("\u{1b}[200~"), "{pasted:?}");
    assert!(!pasted.contains('\u{7}'), "{pasted:?}");
    assert!(pasted.contains("before") && pasted.contains("after"));
}

#[tokio::test]
async fn a_second_send_before_the_first_settles_is_not_ready_as_in_flight() {
    let sl = world();
    target(&sl, "send-twice");
    sl.delivery.park_settle();
    let ctx = sl.ctx().clone();
    let first = {
        let caller = session_caller("CALLER");
        tokio::spawn(async move {
            crate::ctl::execute(
                &ctx,
                &caller,
                &json!({"command": "session.send", "args": {"session_id": "send-twice", "text": "one"}}),
                crate::ctl::cancel::CancelToken::never(),
            )
            .await
        })
    };
    for _ in 0..200 {
        if !sl.delivery.pastes().is_empty() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    }

    let second = send(&sl, &session_caller("CALLER"), "send-twice", "two").await;
    sl.delivery.release_settle(true);
    let first = first.await.unwrap();

    assert_eq!(reason(&second), "not_ready", "{second}");
    assert!(
        second["error"]["message"]
            .as_str()
            .unwrap()
            .contains("in_flight"),
        "{second}"
    );
    assert_eq!(first["ok"], true, "{first}");
    assert_eq!(sl.delivery.pastes().len(), 1);
}

#[tokio::test]
async fn the_wake_hold_is_set_through_the_delivery_before_the_paste() {
    let sl = world();
    target(&sl, "send-hold");

    send(&sl, &session_caller("CALLER"), "send-hold", "hi").await;

    assert_eq!(sl.delivery.holds(), vec!["send-hold".to_string()]);
}

#[tokio::test]
async fn a_failed_paste_is_delivery_failed_and_releases_the_marker() {
    let sl = world();
    target(&sl, "send-fail");
    sl.delivery.fail_paste();

    let failed = send(&sl, &session_caller("CALLER"), "send-fail", "one").await;

    assert_eq!(reason(&failed), "delivery_failed", "{failed}");
    let retry_env = world();
    target(&retry_env, "send-fail");
    let retried = send(&retry_env, &session_caller("CALLER"), "send-fail", "two").await;
    assert_eq!(
        retried["ok"], true,
        "the marker must not stay stuck: {retried}"
    );
}

#[tokio::test]
async fn a_submit_that_does_not_confirm_is_delivery_failed_and_releases_the_marker() {
    let sl = world();
    target(&sl, "send-unconfirmed");
    sl.delivery.settle_with(false);

    let failed = send(&sl, &session_caller("CALLER"), "send-unconfirmed", "one").await;
    sl.delivery.settle_with(true);
    let retried = send(&sl, &session_caller("CALLER"), "send-unconfirmed", "two").await;

    assert_eq!(reason(&failed), "delivery_failed", "{failed}");
    assert_eq!(retried["ok"], true, "{retried}");
}

#[tokio::test]
async fn a_target_in_its_delete_grace_window_gets_nothing() {
    let sl = world();
    target(&sl, "send-pending");
    sl.fake().script_frontend(
        "ui.pending-deletes",
        vec![Ok(
            json!({"session_ids": ["send-pending"], "workspace_ids": []}),
        )],
    );

    let out = send(&sl, &session_caller("CALLER"), "send-pending", "hi").await;

    assert_eq!(reason(&out), "pending_delete", "{out}");
    assert!(sl.delivery.pastes().is_empty());
}

#[tokio::test]
async fn without_a_window_there_is_no_grace_window_and_the_send_goes_on() {
    let sl = world();
    target(&sl, "send-nowindow");
    sl.fake().set_ready(false);

    let out = send(&sl, &session_caller("CALLER"), "send-nowindow", "hi").await;

    assert_eq!(out["ok"], true, "{out}");
}

#[tokio::test]
async fn an_external_caller_may_send_to_an_idle_session() {
    let sl = world();
    target(&sl, "send-external");

    let out = send(&sl, &external(), "send-external", "hi").await;

    assert_eq!(out["ok"], true, "{out}");
}
