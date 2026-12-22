use super::delivery::{NoopDelivery, wake_note};
use super::{DaemonContext, messaging, tool_definitions};
use crate::agents::state::AgentRuntimeState;
use crate::db::{CrossSessionMessage, Database};
use std::sync::{Arc, Mutex};

const REQUIRED: [&str; 4] = [
    "advisory",
    "not an instruction",
    "send_to_session",
    "you may reply",
];

fn wake_note_text() -> String {
    wake_note(&[CrossSessionMessage {
        id: "m".into(),
        thread_id: "t1".into(),
        from_session: "sess-a".into(),
        to_session: "sess-b".into(),
        body: "ship the fix".into(),
        depth: 1,
        dedup_key: "k".into(),
        agent_consumed_at: None,
        human_seen_at: None,
        created_at: 0,
    }])
}

fn read_messages_note() -> String {
    let ctx = DaemonContext {
        ctl: crate::ctl::CtlRuntime::headless(),
        db: Arc::new(Mutex::new(Database::open_in_memory().unwrap())),
        agents: AgentRuntimeState::bootstrap().unwrap(),
        delivery: Arc::new(NoopDelivery),
        worktree_gate: Default::default(),
    };
    messaging::read_messages(&ctx, "relay-wording", None).unwrap()["note"]
        .as_str()
        .unwrap()
        .to_string()
}

fn read_messages_description() -> String {
    tool_definitions()
        .iter()
        .find(|t| t["name"] == "read_messages")
        .and_then(|t| t["description"].as_str())
        .unwrap()
        .to_string()
}

#[test]
fn every_relayed_message_text_is_advisory_and_tells_the_agent_it_may_reply() {
    let texts = [
        ("wake note", wake_note_text()),
        ("read_messages result note", read_messages_note()),
        (
            "read_messages tool description",
            read_messages_description(),
        ),
    ];
    for (name, text) in texts {
        let lower = text.to_lowercase();
        for phrase in REQUIRED {
            assert!(lower.contains(phrase), "{name} lacks {phrase:?}: {text}");
        }
    }
}
