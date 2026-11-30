use super::ConnIdentity;
use crate::agents::state::AgentRuntimeState;

#[cfg(target_os = "linux")]
#[test]
fn without_a_peer_pid_the_hint_does_not_identify_the_caller() {
    let agents = AgentRuntimeState::bootstrap().unwrap();
    agents.mark_live("s1", "pty1");
    let mut identity = ConnIdentity::new(None);

    assert_eq!(identity.resolve(&agents, Some("s1")), None);
    assert_eq!(identity.resolve(&agents, None), None);
}
