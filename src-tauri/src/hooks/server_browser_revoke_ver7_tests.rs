use super::revoke_browser_on_session_end;
use crate::agents::state::AgentRuntimeState;
use crate::browser_agent::fake_host::rig;
use crate::browser_agent::host::BrowserAgentHost;

fn live_state() -> AgentRuntimeState {
    let state = AgentRuntimeState::bootstrap().unwrap();
    state.mark_live("s1", "pty-1");
    state
}

#[test]
fn the_browser_permission_ends_when_the_agent_exits_inside_a_live_shell() {
    let rig = rig();
    rig.fake.set_on("s1", true);
    let state = live_state();

    revoke_browser_on_session_end(&*rig.fake, &state, "s1", true, Some("other"));

    assert!(!rig.fake.is_on("s1"));
    assert_eq!(rig.fake.revoked(), vec!["s1".to_string()]);
}

#[test]
fn a_clear_or_resume_keeps_the_browser_permission() {
    let rig = rig();
    rig.fake.set_on("s1", true);
    let state = live_state();

    revoke_browser_on_session_end(&*rig.fake, &state, "s1", true, Some("clear"));
    revoke_browser_on_session_end(&*rig.fake, &state, "s1", true, Some("resume"));

    assert!(rig.fake.is_on("s1"));
}

#[test]
fn a_nested_agent_ending_keeps_the_browser_permission() {
    let rig = rig();
    rig.fake.set_on("s1", true);
    let state = live_state();

    revoke_browser_on_session_end(&*rig.fake, &state, "s1", false, Some("other"));

    assert!(rig.fake.is_on("s1"));
}

#[test]
fn a_session_end_without_a_live_pty_does_not_revoke() {
    let rig = rig();
    rig.fake.set_on("s1", true);
    let state = AgentRuntimeState::bootstrap().unwrap();

    revoke_browser_on_session_end(&*rig.fake, &state, "s1", true, Some("other"));

    assert!(rig.fake.is_on("s1"));
}
