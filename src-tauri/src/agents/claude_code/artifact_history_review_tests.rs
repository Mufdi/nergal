use super::artifact_history_tests::{World, plain};
use crate::commands::artifacts::index_conversation;
use crate::hooks::events::HookEvent;
use crate::hooks::server::record_cc_conversation_id;

fn claude_session_in(conversation: &str) -> World {
    let w = World::new();
    w.session("s1", "claude-code", conversation);
    w
}

/// What the hook server does with a top-level event. A `SessionEnd` carries no agent chain,
/// so the one of a nested run also counts as top level.
fn hook(w: &World, event: HookEvent) {
    let ids = record_cc_conversation_id(&w.db.lock().unwrap(), "s1", &event);
    let projects = w.tmp.path().join("projects");
    for id in ids {
        index_conversation(&w.db, "s1", &id, std::slice::from_ref(&projects));
    }
}

fn starts(w: &World, conversation: &str) {
    hook(
        w,
        HookEvent::SessionStart {
            session_id: conversation.into(),
        },
    );
}

fn ends(w: &World, conversation: &str) {
    hook(
        w,
        HookEvent::SessionEnd {
            session_id: conversation.into(),
            reason: None,
        },
    );
}

fn listed_ids(w: &World) -> Vec<String> {
    w.list("s1").into_iter().map(|e| e.id).collect()
}

fn remembered_rows(w: &World, conversation: &str) -> i64 {
    w.db.lock()
        .unwrap()
        .conn()
        .query_row(
            "SELECT COUNT(*) FROM session_conversations
             WHERE session_id = 's1' AND conversation_id = ?1",
            [conversation],
            |r| r.get(0),
        )
        .unwrap()
}

#[test]
fn a_nested_headless_run_is_not_a_conversation_of_the_session() {
    let w = claude_session_in("c1");
    w.transcript("c1", &[plain("10:00", "a1", "Own")]);
    w.transcript("n1", &[plain("10:10", "a9", "Nested")]);

    ends(&w, "n1");

    assert_eq!(listed_ids(&w), ["a1"]);
    assert_eq!(remembered_rows(&w, "n1"), 0);
}

#[test]
fn the_end_of_a_remembered_earlier_conversation_is_still_indexed() {
    let w = claude_session_in("c1");
    w.transcript("c1", &[plain("10:00", "a1", "One")]);
    w.transcript("c2", &[]);
    starts(&w, "c2");
    w.transcript(
        "c1",
        &[plain("10:00", "a1", "One"), plain("10:30", "a2", "Two")],
    );

    ends(&w, "c1");
    std::fs::remove_file(w.tmp.path().join("projects/-repo/c1.jsonl")).unwrap();

    assert_eq!(listed_ids(&w), ["a2", "a1"]);
}
