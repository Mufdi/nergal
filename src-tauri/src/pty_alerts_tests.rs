use super::*;
use crate::agents::AgentId;
use crate::terminal::alerts::{
    AlertIdentity, AlertRelay, OutAlert, ProgressState, ProgressUpdate, owner_of,
};
use serde_json::json;
use std::time::{Duration, Instant};
use termwiz::escape::parser::Parser;

fn identity(term_key: &str) -> AlertIdentity {
    AlertIdentity {
        term_key: term_key.to_string(),
        owner: owner_of(term_key).map(str::to_string),
        pty_id: "P1".to_string(),
    }
}

#[test]
fn a_notify_payload_carries_identity_title_and_body() {
    let alert = OutAlert::Notify {
        title: Some("Deploy".into()),
        body: "Done".into(),
    };
    assert_eq!(
        alert_payload(&identity("S1::x1"), &alert),
        json!({
            "term_key": "S1::x1",
            "session_id": "S1",
            "pty_id": "P1",
            "kind": "notify",
            "title": "Deploy",
            "body": "Done",
        })
    );
}

#[test]
fn a_free_shell_bell_payload_has_a_null_owner() {
    let payload = alert_payload(&identity("free::x9"), &OutAlert::Bell);
    assert_eq!(payload["kind"], json!("bell"));
    assert_eq!(payload["term_key"], json!("free::x9"));
    assert_eq!(payload["session_id"], json!(null));
}

#[test]
fn free_shell_has_no_owner() {
    let alert = OutAlert::Notify {
        title: None,
        body: "Done".into(),
    };
    let payload = alert_payload(&identity("free::x9"), &alert);
    assert_eq!(payload["kind"], json!("notify"));
    assert_eq!(payload["term_key"], json!("free::x9"));
    assert_eq!(payload["session_id"], json!(null));
}

#[test]
fn a_progress_payload_carries_state_and_value() {
    let update = ProgressUpdate {
        state: Some(ProgressState::Paused),
        value: Some(30),
    };
    assert_eq!(
        progress_payload(&identity("S1"), &update),
        json!({
            "term_key": "S1",
            "session_id": "S1",
            "pty_id": "P1",
            "state": "paused",
            "value": 30,
        })
    );
}

#[test]
fn a_progress_removal_payload_has_null_state_and_value() {
    let removal = ProgressUpdate {
        state: None,
        value: None,
    };
    let payload = progress_payload(&identity("S1::x1"), &removal);
    assert_eq!(payload["state"], json!(null));
    assert_eq!(payload["value"], json!(null));
    assert_eq!(payload["session_id"], json!("S1"));
}

#[test]
#[allow(clippy::type_complexity)]
fn claude_code_terminal_toasts_are_dropped() {
    let cc = AgentId::claude_code();
    let codex = AgentId::codex();
    let cases: [(&str, &str, Option<&str>, Option<&AgentId>, bool); 5] = [
        ("claude agent terminal", "S1", Some("S1"), Some(&cc), true),
        (
            "codex agent terminal",
            "S1",
            Some("S1"),
            Some(&codex),
            false,
        ),
        (
            "aux shell of claude",
            "S1::x1",
            Some("S1"),
            Some(&cc),
            false,
        ),
        ("free shell", "free::x1", None, None, false),
        ("agent not registered yet", "S1", Some("S1"), None, false),
    ];
    for (name, key, owner, agent, expected) in cases {
        assert_eq!(drops_agent_toast(key, owner, agent), expected, "{name}");
    }
}

fn relay_with_progress() -> AlertRelay {
    let relay = AlertRelay::new();
    for action in Parser::new().parse_as_vec(b"\x1b]9;4;1;40\x07") {
        relay.observe(&action);
    }
    let _ = relay.drain(Instant::now());
    relay
}

fn drain_until_closed(relay: &AlertRelay) -> Vec<OutAlert> {
    let relay = relay.clone();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut all = Vec::new();
        while let Some(batch) = relay.wait_drain() {
            all.extend(batch);
        }
        let _ = tx.send(all);
    });
    rx.recv_timeout(Duration::from_secs(2))
        .expect("wait_drain must end after on_reader_eof")
}

#[test]
fn exit_clears_progress() {
    let relay = relay_with_progress();
    on_reader_eof(&relay, true);
    assert_eq!(
        drain_until_closed(&relay),
        vec![OutAlert::Progress(ProgressUpdate {
            state: None,
            value: None,
        })]
    );
}

#[test]
fn eof_of_a_shell_terminal_closes_the_relay_and_queues_the_removal() {
    let relay = relay_with_progress();
    on_reader_eof(&relay, false);
    assert_eq!(
        drain_until_closed(&relay),
        vec![OutAlert::Progress(ProgressUpdate {
            state: None,
            value: None,
        })]
    );
}
