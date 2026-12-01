use super::*;

const ID: &str = "6cce26b9-2106-4a01-a845-3799313c3675";

fn entry(kind: &str, session_id: &str, status: Option<&str>) -> String {
    let status = status
        .map(|s| format!(r#","status":"{s}""#))
        .unwrap_or_default();
    format!(
        r#"{{"id":"6cce26b9","cwd":"/work/repo","kind":"{kind}","startedAt":123,"sessionId":"{session_id}","name":"x"{status}}}"#
    )
}

fn listing(entries: &[String]) -> String {
    format!("[{}]", entries.join(","))
}

#[test]
fn idle_background_entry_is_stopped_then_resumed() {
    let json = listing(&[entry("background", ID, Some("idle"))]);
    assert_eq!(resume_gate(&json, ID), ResumeGate::StopThenResume);
}

#[test]
fn background_entry_without_status_is_stopped_then_resumed() {
    let json = listing(&[entry("background", ID, None)]);
    assert_eq!(resume_gate(&json, ID), ResumeGate::StopThenResume);
}

#[test]
fn background_entry_with_pid_and_blocked_state_is_stopped_then_resumed() {
    let json = format!(
        r#"[{{"pid":264882,"id":"6cce26b9","cwd":"/work/repo","kind":"background","startedAt":123,"sessionId":"{ID}","name":"x","status":"idle","state":"blocked"}}]"#
    );
    assert_eq!(resume_gate(&json, ID), ResumeGate::StopThenResume);
}

#[test]
fn busy_background_entry_is_refused_with_the_stop_hint() {
    let json = listing(&[entry("background", ID, Some("busy"))]);
    assert_eq!(
        resume_gate(&json, ID),
        ResumeGate::Refuse(busy_background_error(ID))
    );
}

#[test]
fn busy_error_names_the_conversation_in_the_stop_command() {
    assert_eq!(
        busy_background_error(ID),
        "This session is running a turn in Claude Code's background. Wait for it to finish, or run `claude stop 6cce26b9-2106-4a01-a845-3799313c3675` and open it again."
    );
}

#[test]
fn interactive_entry_with_the_same_id_is_left_alone() {
    let json = listing(&[entry("interactive", ID, Some("busy"))]);
    assert_eq!(resume_gate(&json, ID), ResumeGate::Resume);
}

#[test]
fn background_decision_wins_over_an_interactive_entry_with_the_same_id() {
    let json = listing(&[
        entry("interactive", ID, Some("idle")),
        entry("background", ID, Some("idle")),
    ]);
    assert_eq!(resume_gate(&json, ID), ResumeGate::StopThenResume);
}

#[test]
fn background_session_with_another_id_does_not_gate_this_resume() {
    let json = listing(&[entry(
        "background",
        "11111111-2222-3333-4444-555555555555",
        Some("busy"),
    )]);
    assert_eq!(resume_gate(&json, ID), ResumeGate::Resume);
}

#[test]
fn empty_listing_resumes() {
    assert_eq!(resume_gate("[]", ID), ResumeGate::Resume);
}

#[test]
fn disabled_agent_view_message_resumes_as_before() {
    let text = "'claude agents --json' is disabled by CLAUDE_CODE_DISABLE_AGENT_VIEW.";
    assert_eq!(resume_gate(text, ID), ResumeGate::Resume);
}

#[test]
fn empty_output_resumes_as_before() {
    assert_eq!(resume_gate("", ID), ResumeGate::Resume);
}

#[test]
fn json_object_instead_of_array_resumes_as_before() {
    let json = format!(
        r#"{{"agents":[{}]}}"#,
        entry("background", ID, Some("idle"))
    );
    assert_eq!(resume_gate(&json, ID), ResumeGate::Resume);
}

#[test]
fn check_target_is_the_id_for_claude_code_resuming_a_conversation() {
    assert_eq!(background_check_target(true, Some(ID)), Some(ID));
}

#[test]
fn check_target_skips_a_fresh_launch() {
    assert_eq!(background_check_target(true, None), None);
}

#[test]
fn check_target_skips_resume_pick() {
    assert_eq!(background_check_target(true, Some("resume_pick")), None);
}

#[test]
fn check_target_skips_continue() {
    assert_eq!(background_check_target(true, Some("continue")), None);
}

#[test]
fn check_target_skips_agents_other_than_claude_code() {
    assert_eq!(background_check_target(false, Some(ID)), None);
}
