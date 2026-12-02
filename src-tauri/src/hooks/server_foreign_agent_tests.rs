use super::is_foreign_agent_event;

#[test]
fn only_two_differing_values_make_an_event_foreign() {
    let cases = [
        (Some("codex"), Some("claude-code"), true),
        (Some("codex"), Some("codex"), false),
        (None, Some("claude-code"), false),
        (Some("codex"), None, false),
    ];
    for (tag, session_agent, expected) in cases {
        assert_eq!(
            is_foreign_agent_event(tag, session_agent),
            expected,
            "tag={tag:?} session_agent={session_agent:?}"
        );
    }
}
