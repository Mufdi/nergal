use super::*;
use crate::agents::AgentId;
use crate::terminal::alerts::{OutAlert, ProgressState, ProgressUpdate};

fn notify() -> OutAlert {
    OutAlert::Notify {
        title: None,
        body: "x".into(),
    }
}

fn progress() -> OutAlert {
    OutAlert::Progress(ProgressUpdate {
        state: Some(ProgressState::Normal),
        value: Some(40),
    })
}

#[test]
fn a_claude_code_main_terminal_still_emits_bell_and_progress() {
    let claude = AgentId::claude_code();
    assert_eq!(
        alert_route("S1", Some("S1"), Some(&claude), &OutAlert::Bell),
        AlertRoute::Alert
    );
    assert_eq!(
        alert_route("S1", Some("S1"), Some(&claude), &progress()),
        AlertRoute::Progress
    );
}

#[test]
fn claude_code_terminal_toast_does_not_duplicate_a_hook_notification() {
    let claude = AgentId::claude_code();
    assert_eq!(
        alert_route("S1", Some("S1"), Some(&claude), &notify()),
        AlertRoute::Drop
    );
}

#[test]
fn osc_9_from_a_claude_code_agent_terminal() {
    let claude = AgentId::claude_code();
    let alert = OutAlert::Notify {
        title: None,
        body: "Build done".into(),
    };
    assert_eq!(
        alert_route("S1", Some("S1"), Some(&claude), &alert),
        AlertRoute::Drop
    );
}

#[test]
fn codex_terminal_toasts_are_kept() {
    let codex = AgentId::codex();
    assert_eq!(
        alert_route("S1", Some("S1"), Some(&codex), &notify()),
        AlertRoute::Alert
    );
}

#[test]
fn toasts_from_other_terminals_are_emitted() {
    let claude = AgentId::claude_code();
    assert_eq!(
        alert_route("S1::x1", Some("S1"), Some(&claude), &notify()),
        AlertRoute::Alert
    );
    assert_eq!(
        alert_route("free::x1", None, None, &notify()),
        AlertRoute::Alert
    );
    assert_eq!(
        alert_route("S1", Some("S1"), None, &notify()),
        AlertRoute::Alert
    );
}
