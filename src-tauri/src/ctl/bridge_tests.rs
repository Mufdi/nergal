use super::*;
use crate::ctl::cancel::{self, CancelToken};
use crate::ctl::fake_host::session_row;
use crate::ctl::host::ActivationKind;
use serde_json::json;
use std::collections::HashSet;
use std::sync::{Arc, Mutex};

type Log = Arc<Mutex<Vec<(String, Value)>>>;

fn emitter() -> (Log, Arc<Emit>) {
    let log: Log = Arc::new(Mutex::new(Vec::new()));
    let sink = log.clone();
    let emit: Arc<Emit> = Arc::new(move |event: &str, payload: Value| {
        sink.lock().unwrap().push((event.to_string(), payload));
    });
    (log, emit)
}

async fn emitted_id(log: &Log, event: &str) -> String {
    for _ in 0..400 {
        let found = log
            .lock()
            .unwrap()
            .iter()
            .find(|(name, _)| name == event)
            .map(|(_, payload)| payload["id"].as_str().unwrap().to_string());
        if let Some(id) = found {
            return id;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    panic!("{event} was never emitted");
}

fn prompt() -> ConfirmPrompt {
    ConfirmPrompt {
        caller_label: "api-fix".into(),
        command: "settings.set".into(),
        args_pretty: r#"{"key":"claude_binary"}"#.into(),
        why: "changes which binary runs".into(),
        details: Vec::new(),
    }
}

#[tokio::test]
async fn webview_not_ready() {
    let bridge = CtlBridge::default();
    let (log, emit) = emitter();

    let result = bridge
        .call(
            &*emit,
            "theme.list",
            json!({}),
            Duration::from_secs(1),
            CallOrigin::Normal,
        )
        .await;

    assert_eq!(result.unwrap_err().reason, "frontend_unavailable");
    assert!(log.lock().unwrap().is_empty());
}

#[tokio::test]
async fn frontend_answers() {
    let bridge = Arc::new(CtlBridge::default());
    bridge.set_ready("boot-1".into());
    let (log, emit) = emitter();
    let waiting = {
        let bridge = bridge.clone();
        tokio::spawn(async move {
            bridge
                .call(
                    &*emit,
                    "theme.set",
                    json!({"id": "v1-light"}),
                    Duration::from_secs(5),
                    CallOrigin::Normal,
                )
                .await
        })
    };

    let id = emitted_id(&log, "ctl:request").await;
    let payload = log.lock().unwrap()[0].1.clone();
    assert_eq!(payload["command"], json!("theme.set"));
    assert_eq!(payload["args"], json!({"id": "v1-light"}));
    assert!(bridge.respond(
        &id,
        json!({"ok": true, "result": {"theme_mode": "v1-light"}})
    ));

    assert_eq!(
        waiting.await.unwrap(),
        Ok(json!({"theme_mode": "v1-light"}))
    );
}

#[tokio::test]
async fn a_frontend_error_reply_becomes_a_ctl_error() {
    let bridge = Arc::new(CtlBridge::default());
    bridge.set_ready("boot-1".into());
    let (log, emit) = emitter();
    let waiting = {
        let bridge = bridge.clone();
        tokio::spawn(async move {
            bridge
                .call(
                    &*emit,
                    "theme.set",
                    json!({}),
                    Duration::from_secs(5),
                    CallOrigin::Normal,
                )
                .await
        })
    };

    let id = emitted_id(&log, "ctl:request").await;
    bridge.respond(
        &id,
        json!({"ok": false, "error": {"reason": "unknown_theme", "message": "no such theme"}}),
    );

    let err = waiting.await.unwrap().unwrap_err();
    assert_eq!(err.reason, "unknown_theme");
    assert_eq!(err.message, "no such theme");
}

#[tokio::test]
async fn frontend_never_answers() {
    let bridge = CtlBridge::default();
    bridge.set_ready("boot-1".into());
    let (log, emit) = emitter();

    let result = bridge
        .call(
            &*emit,
            "theme.list",
            json!({}),
            Duration::from_millis(50),
            CallOrigin::Normal,
        )
        .await;

    assert_eq!(result.unwrap_err().reason, "frontend_timeout");
    let id = emitted_id(&log, "ctl:request").await;
    assert!(
        !bridge.respond(&id, json!({"ok": true, "result": {}})),
        "the late reply is ignored"
    );
}

#[test]
fn a_reply_for_an_unknown_id_is_ignored() {
    let bridge = CtlBridge::default();

    assert!(!bridge.respond("not-an-id", json!({"ok": true, "result": {}})));
}

#[tokio::test]
async fn reload_drains_waiting_calls() {
    let bridge = Arc::new(CtlBridge::default());
    bridge.set_ready("boot-1".into());
    let (log, emit) = emitter();
    let call = {
        let (bridge, emit) = (bridge.clone(), emit.clone());
        tokio::spawn(async move {
            bridge
                .call(
                    &*emit,
                    "theme.set",
                    json!({"id": "v1-light"}),
                    Duration::from_secs(60),
                    CallOrigin::Normal,
                )
                .await
        })
    };
    emitted_id(&log, "ctl:request").await;

    bridge.reset();

    let outcome = tokio::time::timeout(Duration::from_secs(2), call)
        .await
        .expect("the call must not wait for its 60 seconds")
        .unwrap();
    assert_eq!(outcome.unwrap_err().reason, "frontend_unavailable");
    assert!(!bridge.frontend_ready());
}

#[tokio::test]
async fn reload_drops_pending_confirmations() {
    let bridge = Arc::new(CtlBridge::default());
    bridge.set_ready("boot-1".into());
    let (log, emit) = emitter();
    let confirm = {
        let (bridge, emit) = (bridge.clone(), emit.clone());
        tokio::spawn(async move {
            let mut token = CancelToken::never();
            bridge
                .confirm(&*emit, prompt(), Duration::from_secs(60), &mut token)
                .await
        })
    };
    emitted_id(&log, "ctl:confirm").await;

    bridge.reset();

    let outcome = tokio::time::timeout(Duration::from_secs(2), confirm)
        .await
        .expect("the confirmation must not wait for its 60 seconds")
        .unwrap();
    assert_eq!(outcome, ConfirmOutcome::Unavailable);
}

#[tokio::test]
async fn a_confirm_reply_maps_to_allow_or_deny() {
    for (reply, expected) in [
        (json!({"allow": true}), ConfirmOutcome::Allow),
        (json!({"allow": false}), ConfirmOutcome::Deny),
    ] {
        let bridge = Arc::new(CtlBridge::default());
        bridge.set_ready("boot-1".into());
        let (log, emit) = emitter();
        let waiting = {
            let bridge = bridge.clone();
            tokio::spawn(async move {
                let mut token = CancelToken::never();
                bridge
                    .confirm(&*emit, prompt(), Duration::from_secs(5), &mut token)
                    .await
            })
        };

        let id = emitted_id(&log, "ctl:confirm").await;
        let payload = log.lock().unwrap()[0].1.clone();
        assert_eq!(payload["command"], json!("settings.set"));
        assert_eq!(payload["caller_label"], json!("api-fix"));
        assert!(bridge.respond(&id, reply));

        assert_eq!(waiting.await.unwrap(), expected);
    }
}

#[tokio::test]
async fn an_unanswered_confirm_times_out_and_closes_the_dialog() {
    let bridge = CtlBridge::default();
    bridge.set_ready("boot-1".into());
    let (log, emit) = emitter();
    let mut token = CancelToken::never();

    let outcome = bridge
        .confirm(&*emit, prompt(), Duration::from_millis(50), &mut token)
        .await;

    assert_eq!(outcome, ConfirmOutcome::TimedOut);
    assert!(
        log.lock()
            .unwrap()
            .iter()
            .any(|(event, _)| event == "ctl:confirm-cancel")
    );
}

#[tokio::test]
async fn a_cancelled_confirm_closes_the_dialog() {
    let bridge = CtlBridge::default();
    bridge.set_ready("boot-1".into());
    let (log, emit) = emitter();
    let (source, mut token) = cancel::channel();
    source.cancel();

    let outcome = bridge
        .confirm(&*emit, prompt(), Duration::from_secs(5), &mut token)
        .await;

    assert_eq!(outcome, ConfirmOutcome::Cancelled);
    assert!(
        log.lock()
            .unwrap()
            .iter()
            .any(|(event, _)| event == "ctl:confirm-cancel")
    );
}

#[tokio::test]
async fn a_confirm_without_a_ready_webview_is_unavailable_and_shows_nothing() {
    let bridge = CtlBridge::default();
    let (log, emit) = emitter();
    let mut token = CancelToken::never();

    let outcome = bridge
        .confirm(&*emit, prompt(), Duration::from_secs(5), &mut token)
        .await;

    assert_eq!(outcome, ConfirmOutcome::Unavailable);
    assert!(log.lock().unwrap().is_empty());
}

#[test]
fn set_ready_hands_back_the_deferred_activations_once() {
    let bridge = CtlBridge::default();
    for id in ["a", "b"] {
        bridge.defer_activation(DeferredActivation {
            session: session_row(id, "W1", id),
            kind: ActivationKind::Create,
        });
    }

    let first = bridge.set_ready("boot-1".into());
    let second = bridge.set_ready("boot-2".into());

    assert_eq!(
        first
            .iter()
            .map(|a| a.session.id.as_str())
            .collect::<Vec<_>>(),
        vec!["a", "b"]
    );
    assert!(second.is_empty());
    assert!(bridge.frontend_ready());
}

#[test]
fn a_deferred_entry_is_taken_by_session_id() {
    let bridge = CtlBridge::default();
    bridge.defer_activation(DeferredActivation {
        session: session_row("a", "W1", "a"),
        kind: ActivationKind::Create,
    });

    assert!(bridge.take_deferred("b").is_none());
    assert_eq!(
        bridge.take_deferred("a").map(|a| a.session.id),
        Some("a".to_string())
    );
    assert!(bridge.take_deferred("a").is_none());
}

#[test]
fn request_ids_are_128_bit_random_values() {
    let ids: Vec<u128> = (0..10_000).map(|_| CtlBridge::random_id()).collect();

    let unique: HashSet<u128> = ids.iter().copied().collect();
    assert_eq!(unique.len(), ids.len());
    assert!(
        ids.windows(2)
            .all(|pair| pair[1] != pair[0].wrapping_add(1))
    );
    assert!(
        ids.iter().any(|id| *id > u128::from(u64::MAX)),
        "ids use the full 128 bits"
    );
}
