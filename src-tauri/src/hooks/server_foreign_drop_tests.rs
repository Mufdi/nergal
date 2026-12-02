use std::cell::Cell;

use serde_json::json;

use super::should_drop_foreign_event;

#[test]
fn a_codex_tagged_event_in_a_claude_session_is_dropped() {
    let event = json!({"nergal_agent": "codex"});
    assert!(should_drop_foreign_event(Some(&event), Some("s1"), |_| {
        Some("claude-code".into())
    }));
}

#[test]
fn a_matching_tag_is_kept() {
    let event = json!({"nergal_agent": "codex"});
    assert!(!should_drop_foreign_event(Some(&event), Some("s1"), |_| {
        Some("codex".into())
    }));
}

#[test]
fn an_untagged_event_is_kept_without_a_session_lookup() {
    let event = json!({"hook_event_name": "Stop"});
    let lookups = Cell::new(0);
    let dropped = should_drop_foreign_event(Some(&event), Some("s1"), |_| {
        lookups.set(lookups.get() + 1);
        Some("claude-code".into())
    });
    assert!(!dropped);
    assert_eq!(lookups.get(), 0);
}

#[test]
fn an_event_without_a_session_id_or_an_unknown_session_is_kept() {
    let event = json!({"nergal_agent": "codex"});
    assert!(!should_drop_foreign_event(Some(&event), None, |_| {
        Some("claude-code".into())
    }));
    assert!(!should_drop_foreign_event(Some(&event), Some("s1"), |_| {
        None
    }));
    assert!(!should_drop_foreign_event(None, Some("s1"), |_| {
        Some("claude-code".into())
    }));
}
