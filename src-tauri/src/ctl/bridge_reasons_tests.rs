use super::*;
use crate::ctl::CtlError;
use serde_json::json;
use std::sync::{Arc, Mutex};

type Log = Arc<Mutex<Vec<(String, Value)>>>;

async fn reason_after_reply(reason: &str) -> CtlError {
    let bridge = Arc::new(CtlBridge::default());
    bridge.set_ready("boot-1".into());
    let log: Log = Arc::new(Mutex::new(Vec::new()));
    let sink = log.clone();
    let emit: Arc<Emit> = Arc::new(move |event: &str, payload: Value| {
        sink.lock().unwrap().push((event.to_string(), payload));
    });
    let waiting = {
        let bridge = bridge.clone();
        tokio::spawn(async move {
            bridge
                .call(
                    &*emit,
                    "pane.split",
                    json!({}),
                    Duration::from_secs(5),
                    CallOrigin::Normal,
                )
                .await
        })
    };
    let id = loop {
        let found = log
            .lock()
            .unwrap()
            .iter()
            .find(|(name, _)| name == "ctl:request")
            .map(|(_, payload)| payload["id"].as_str().unwrap().to_string());
        if let Some(id) = found {
            break id;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    };
    bridge.respond(
        &id,
        json!({"ok": false, "error": {"reason": reason, "message": "refused"}}),
    );
    waiting.await.unwrap().unwrap_err()
}

#[tokio::test]
async fn the_window_reasons_of_the_spec_reach_the_agent_unchanged() {
    for reason in [
        "no_room",
        "tab_dirty",
        "not_active",
        "not_in_window",
        "zone_required",
        "unknown_action",
        "last_pane",
        "pending_delete",
    ] {
        let err = reason_after_reply(reason).await;

        assert_eq!(err.reason, reason);
    }
}

#[tokio::test]
async fn an_unknown_reason_is_still_frontend_error() {
    let err = reason_after_reply("made_up").await;

    assert_eq!(err.reason, "frontend_error");
}

#[test]
fn every_reason_of_the_shared_list_passes_through() {
    let reasons: Vec<String> =
        serde_json::from_str(include_str!("../../../src/lib/ctl/frontend-reasons.json")).unwrap();

    assert!(reasons.len() > 20);
    for reason in reasons {
        let reply = json!({"error": {"reason": reason, "message": "m"}});

        assert_eq!(frontend_error(&reply).reason, reason);
    }
}
