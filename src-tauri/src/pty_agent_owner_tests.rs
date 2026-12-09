use super::*;
use crate::agents::AgentId;
use crate::agents::state::{AgentRuntimeState, OwnerIdentity, StatusChange, TurnOwner};
use crate::terminal::program_status::{ProgramStatus, RootState};

const AGENT: i32 = 801;
const CODEX: i32 = 4321;
const SHELL: u32 = 500;

fn live(sid: &str) -> AgentRuntimeState {
    let agents = AgentRuntimeState::bootstrap().unwrap();
    agents.register_session(sid, AgentId::claude_code());
    agents.mark_live(sid, "pty-1");
    agents.set_shell_pid(sid, "pty-1", SHELL);
    agents
}

fn foreground(group: i32) -> impl FnOnce() -> ForegroundProbe {
    move || ForegroundProbe {
        group: Some(group),
        canonical: Some(false),
    }
}

fn first_idle() -> StatusChange {
    StatusChange {
        previous: None,
        current: Some(ProgramStatus {
            state: RootState::Idle,
            kind: None,
            msg: None,
        }),
    }
}

#[test]
fn the_claude_osc_query_records_the_foreground_leader_as_the_owner() {
    let agents = live("qo-query");

    record_query_owner(&agents, "qo-query", "pty-1", foreground(AGENT));

    assert_eq!(agents.turn_owner("qo-query"), Some(TurnOwner::Group(AGENT)));
    assert_eq!(
        agents.owner_identity("qo-query").map(|i| i.agent_pids),
        Some(vec![801])
    );
}

#[test]
fn the_shell_group_never_becomes_the_owner_at_the_osc_query() {
    let agents = live("qo-shell");

    record_query_owner(&agents, "qo-shell", "pty-1", foreground(500));

    assert_eq!(agents.turn_owner("qo-shell"), None);
}

#[test]
fn a_first_idle_report_keeps_the_owner_recorded_at_session_start() {
    let agents = live("qo-idle");
    agents.record_turn_owner("qo-idle", "pty-1", TurnOwner::Group(AGENT));
    agents.record_owner_identity(
        "qo-idle",
        "pty-1",
        OwnerIdentity {
            leader_start: Some(10),
            agent_pids: vec![801, 802],
        },
    );

    record_osc_turn_owner(
        &agents,
        "qo-idle",
        "pty-1",
        &first_idle(),
        foreground(AGENT),
    );

    assert_eq!(agents.turn_owner("qo-idle"), Some(TurnOwner::Group(AGENT)));
    assert_eq!(
        agents.owner_identity("qo-idle").map(|i| i.agent_pids),
        Some(vec![801, 802])
    );
}

#[test]
fn a_first_idle_report_of_codex_records_its_leader_as_the_owner() {
    let agents = live("qo-codex");

    record_osc_turn_owner(
        &agents,
        "qo-codex",
        "pty-1",
        &first_idle(),
        foreground(CODEX),
    );

    assert_eq!(agents.turn_owner("qo-codex"), Some(TurnOwner::Group(CODEX)));
}
