use super::ConnIdentity;
use crate::agents::state::AgentRuntimeState;

#[cfg(target_os = "linux")]
mod linux {
    use super::*;
    use crate::platform_proc::{ancestors_of, start_time_of};

    fn me() -> u32 {
        std::process::id()
    }

    fn parent() -> u32 {
        *ancestors_of(me(), 16)
            .first()
            .expect("test process has a parent above init")
    }

    fn agents_with_shell(session: &str, pty: &str, shell: u32) -> AgentRuntimeState {
        let agents = AgentRuntimeState::bootstrap().unwrap();
        agents.mark_live(session, pty);
        agents.set_shell_pid(session, pty, shell);
        agents
    }

    #[test]
    fn a_peer_below_a_live_session_shell_binds_to_that_session() {
        let agents = agents_with_shell("s1", "pty1", parent());
        let mut identity = ConnIdentity::new(Some(me()));

        assert_eq!(identity.resolve(&agents, None).as_deref(), Some("s1"));
        assert_eq!(identity.resolve(&agents, Some("s1")).as_deref(), Some("s1"));
    }

    #[test]
    fn a_peer_outside_every_session_terminal_is_unidentified_with_the_terminal_error() {
        let agents = agents_with_shell("s1", "pty1", u32::MAX - 1);
        let mut identity = ConnIdentity::new(Some(me()));

        assert_eq!(identity.resolve(&agents, Some("s1")), None);
        assert_eq!(identity.resolve(&agents, None), None);
        assert!(
            identity
                .unidentified_message()
                .contains("inside a Nergal session terminal"),
            "unexpected text: {}",
            identity.unidentified_message()
        );
    }

    #[test]
    fn a_changed_start_time_leaves_the_connection_unidentified_for_good() {
        let agents = agents_with_shell("s1", "pty1", parent());
        let real = start_time_of(me()).expect("own start time");
        let mut intact = ConnIdentity::with_recorded_start_time(Some(me()), Some(real));
        let mut identity = ConnIdentity::with_recorded_start_time(Some(me()), Some(real + 1));

        assert_eq!(intact.resolve(&agents, None).as_deref(), Some("s1"));
        assert_eq!(identity.resolve(&agents, None), None);
        assert_eq!(identity.resolve(&agents, Some("s1")), None);
    }

    #[test]
    fn a_shell_registered_after_the_first_frame_binds_on_the_next_frame() {
        let agents = AgentRuntimeState::bootstrap().unwrap();
        agents.mark_live("s1", "pty1");
        let mut identity = ConnIdentity::new(Some(me()));

        assert_eq!(identity.resolve(&agents, Some("s1")), None);

        agents.set_shell_pid("s1", "pty1", parent());

        assert_eq!(identity.resolve(&agents, Some("s1")).as_deref(), Some("s1"));
    }

    #[test]
    fn a_shell_pid_that_changes_owner_follows_the_live_map() {
        let agents = agents_with_shell("s1", "pty1", parent());
        let mut identity = ConnIdentity::new(Some(me()));
        assert_eq!(identity.resolve(&agents, None).as_deref(), Some("s1"));

        agents.mark_dead("s1");
        agents.mark_live("s2", "pty2");
        agents.set_shell_pid("s2", "pty2", parent());

        assert_eq!(identity.resolve(&agents, None).as_deref(), Some("s2"));
        assert_eq!(identity.resolve(&agents, Some("s1")), None);
    }
}

#[cfg(not(target_os = "linux"))]
#[test]
fn without_a_peer_pid_the_hint_decides() {
    let agents = AgentRuntimeState::bootstrap().unwrap();
    agents.mark_live("s1", "pty1");
    let mut identity = ConnIdentity::new(None);

    assert_eq!(identity.resolve(&agents, Some("s1")).as_deref(), Some("s1"));
    assert_eq!(identity.resolve(&agents, Some("ghost")), None);
}
