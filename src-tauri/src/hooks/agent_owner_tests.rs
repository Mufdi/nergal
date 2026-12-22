use super::{PeerWalk, line_may_end_turn, record_turn_end_owner};
use crate::agents::state::{AgentRuntimeState, TurnOwner};
use crate::hooks::events::HookEvent;
use crate::mcp::DaemonContext;
use crate::mcp::delivery::test_support::MockDelivery;
use crate::mcp::messaging::send_to_session;
use crate::terminal::program_status::{ProgramStatus, ReportAction, RootState};
use std::sync::{Arc, Mutex};

const SHELL: u32 = 500;
const AGENT: i32 = 801;
const RELAUNCHED: i32 = 960;

fn event(json: &str) -> HookEvent {
    serde_json::from_str(json).unwrap()
}

fn session_start() -> HookEvent {
    event(r#"{"hook_event_name":"SessionStart","session_id":"s"}"#)
}

fn stop() -> HookEvent {
    event(r#"{"hook_event_name":"Stop","session_id":"s"}"#)
}

fn live(sid: &str) -> AgentRuntimeState {
    let agents = AgentRuntimeState::bootstrap().unwrap();
    agents.mark_live(sid, "pty-1");
    agents.set_shell_pid(sid, "pty-1", SHELL);
    agents
}

fn walk(foreground: Option<i32>, ancestor_groups: &[i32]) -> PeerWalk {
    let mut walk = PeerWalk {
        foreground,
        ..Default::default()
    };
    #[cfg(target_os = "linux")]
    {
        walk.ancestor_pgrps = ancestor_groups.to_vec();
        walk.ancestor_groups = ancestor_groups
            .iter()
            .map(|g| (u32::try_from(*g).unwrap(), *g))
            .collect();
    }
    #[cfg(not(target_os = "linux"))]
    let _ = ancestor_groups;
    walk
}

#[test]
fn a_top_level_session_start_makes_the_foreground_agent_the_owner_without_any_osc_query() {
    let agents = live("sa-start");

    record_turn_end_owner(
        &agents,
        &session_start(),
        "sa-start",
        true,
        &walk(Some(AGENT), &[AGENT, 500]),
    );

    assert_eq!(agents.turn_owner("sa-start"), Some(TurnOwner::Group(AGENT)));
    assert_eq!(
        agents.owner_identity("sa-start").map(|i| i.agent_pids),
        Some(vec![801])
    );
}

#[test]
fn an_agent_relaunched_in_the_same_pty_replaces_the_owner_at_its_session_start() {
    let agents = live("sa-relaunch");
    record_turn_end_owner(
        &agents,
        &stop(),
        "sa-relaunch",
        true,
        &walk(Some(AGENT), &[AGENT, 500]),
    );

    record_turn_end_owner(
        &agents,
        &session_start(),
        "sa-relaunch",
        true,
        &walk(Some(RELAUNCHED), &[RELAUNCHED, 500]),
    );

    assert_eq!(
        agents.turn_owner("sa-relaunch"),
        Some(TurnOwner::Group(RELAUNCHED))
    );
}

#[test]
fn the_shell_group_an_unreadable_foreground_or_a_subagent_chain_never_become_the_owner() {
    struct Case {
        name: &'static str,
        event: HookEvent,
        top_level: bool,
        foreground: Option<i32>,
    }
    let cases = [
        Case {
            name: "Stop with the shell in the foreground",
            event: stop(),
            top_level: true,
            foreground: Some(500),
        },
        Case {
            name: "SessionStart with the shell in the foreground",
            event: session_start(),
            top_level: true,
            foreground: Some(500),
        },
        Case {
            name: "SessionStart with an unreadable foreground",
            event: session_start(),
            top_level: true,
            foreground: None,
        },
        Case {
            name: "SessionStart of a subagent chain",
            event: session_start(),
            top_level: false,
            foreground: Some(AGENT),
        },
    ];
    for case in cases {
        let agents = live("sa-never");

        record_turn_end_owner(
            &agents,
            &case.event,
            "sa-never",
            case.top_level,
            &walk(case.foreground, &[AGENT, 500]),
        );

        assert_eq!(agents.turn_owner("sa-never"), None, "{}", case.name);
    }
}

#[test]
fn only_turn_boundary_and_start_lines_make_the_hook_reader_probe_the_foreground() {
    let line = |name: &str| format!(r#"{{"hook_event_name":"{name}","nergal_session_id":"s1"}}"#);
    let cases = [
        ("Stop", Some("s1".to_string())),
        ("SessionStart", Some("s1".to_string())),
        ("PreToolUse", None),
    ];
    for (name, expected) in cases {
        assert_eq!(line_may_end_turn(&line(name)), expected, "{name}");
    }
}

fn root(agents: &AgentRuntimeState, sid: &str, state: RootState) {
    agents.apply_program_status(
        sid,
        "pty-1",
        ReportAction::Set(ProgramStatus {
            state,
            kind: None,
            msg: None,
        }),
        1000,
    );
}

fn ctx_for(agents: AgentRuntimeState, mock: &Arc<MockDelivery>) -> DaemonContext {
    DaemonContext {
        ctl: crate::ctl::CtlRuntime::headless(),
        db: Arc::new(Mutex::new(crate::db::Database::open_in_memory().unwrap())),
        agents,
        delivery: mock.clone(),
        worktree_gate: Default::default(),
    }
}

fn enabled() -> crate::config::CrossSessionConfig {
    serde_json::from_str(r#"{"enabled":true}"#).unwrap()
}

fn resumed_at_its_prompt(sid: &str, state: RootState) -> AgentRuntimeState {
    let agents = live(sid);
    record_turn_end_owner(
        &agents,
        &session_start(),
        sid,
        true,
        &walk(Some(AGENT), &[AGENT, 500]),
    );
    root(&agents, sid, state);
    agents.set_activity_for_test(sid, "idle", None, 1);
    agents
}

#[test]
fn a_resumed_session_receives_a_message_before_its_first_turn() {
    let mock = Arc::new(MockDelivery::new(false));
    let ctx = ctx_for(resumed_at_its_prompt("sa-resumed", RootState::Idle), &mock);

    let r = send_to_session(&ctx, &enabled(), "sender", "sa-resumed", "hello", None).unwrap();

    assert_eq!(r["delivery"], "delivered");
    assert_eq!(mock.pastes(), 1);
    mock.settle(true);
}

#[test]
fn a_resumed_session_at_a_startup_dialog_withholds_the_wake() {
    let mock = Arc::new(MockDelivery::new(false));
    let ctx = ctx_for(
        resumed_at_its_prompt("sa-dialog", RootState::Blocked),
        &mock,
    );

    let r = send_to_session(&ctx, &enabled(), "sender", "sa-dialog", "hello", None).unwrap();

    assert_eq!(r["delivery"], "queued");
    assert_eq!(mock.wake_calls(), 0);
}
