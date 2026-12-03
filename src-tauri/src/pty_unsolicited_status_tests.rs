use super::*;
use crate::agents::AgentId;
use crate::agents::state::{StatusChange, TurnOwner};
use crate::terminal::program_status::{ProgramStatus, ReportAction, RootState, parse_report};

const CODEX_GROUP: i32 = 4321;
const SHELL_PID: u32 = 4000;

fn status(state: RootState) -> ProgramStatus {
    ProgramStatus {
        state,
        kind: None,
        msg: None,
    }
}

fn change(previous: Option<RootState>, current: Option<RootState>) -> StatusChange {
    StatusChange {
        previous: previous.map(status),
        current: current.map(status),
    }
}

fn trusted(
    agent: Option<&AgentId>,
    group: Option<i32>,
    shell: Option<u32>,
    exe: Option<&str>,
) -> bool {
    unsolicited_report_trusted(agent, group, shell, exe)
}

#[test]
fn codex_leading_the_foreground_group_is_trusted() {
    let codex = AgentId::codex();
    assert!(trusted(
        Some(&codex),
        Some(CODEX_GROUP),
        Some(SHELL_PID),
        Some("codex")
    ));
    assert!(trusted(
        Some(&codex),
        Some(CODEX_GROUP),
        Some(SHELL_PID),
        Some("codex-tui")
    ));
}

#[test]
fn nothing_but_a_codex_leader_in_its_own_group_is_trusted() {
    let codex = AgentId::codex();
    let claude = AgentId::claude_code();
    let cases: [(&str, Option<&AgentId>, Option<i32>, Option<&str>); 8] = [
        (
            "claude code",
            Some(&claude),
            Some(CODEX_GROUP),
            Some("codex"),
        ),
        ("unknown agent", None, Some(CODEX_GROUP), Some("codex")),
        ("no foreground", Some(&codex), None, Some("codex")),
        (
            "foreground is the shell",
            Some(&codex),
            Some(SHELL_PID as i32),
            Some("codex"),
        ),
        ("node leader", Some(&codex), Some(CODEX_GROUP), Some("node")),
        ("zsh leader", Some(&codex), Some(CODEX_GROUP), Some("zsh")),
        ("cat leader", Some(&codex), Some(CODEX_GROUP), Some("cat")),
        ("unreadable exe", Some(&codex), Some(CODEX_GROUP), None),
    ];
    for (name, agent, group, exe) in cases {
        assert!(!trusted(agent, group, Some(SHELL_PID), exe), "{name}");
    }
}

#[test]
fn codex_exe_lookalikes_are_not_trusted() {
    let codex = AgentId::codex();
    for exe in ["codexx", "mycodex", "codex_shim", ""] {
        assert!(
            !trusted(Some(&codex), Some(CODEX_GROUP), Some(SHELL_PID), Some(exe)),
            "{exe}"
        );
    }
}

#[test]
fn an_unknown_shell_pid_still_trusts_a_codex_leader_in_a_foreign_group() {
    let codex = AgentId::codex();
    assert!(trusted(
        Some(&codex),
        Some(CODEX_GROUP),
        None,
        Some("codex")
    ));
}

#[test]
fn reports_apply_when_armed_or_unsolicited_trusted_but_only_for_agent_ptys() {
    for (agent_session, armed, unsolicited, expected) in [
        (true, true, false, true),
        (true, false, true, true),
        (true, true, true, true),
        (true, false, false, false),
        (false, true, true, false),
        (false, false, true, false),
        (false, true, false, false),
    ] {
        assert_eq!(
            reports_apply(agent_session, armed, unsolicited),
            expected,
            "agent={agent_session} armed={armed} unsolicited={unsolicited}"
        );
    }
}

#[test]
fn codex_report_bodies_parse_to_done_blocked_and_clear() {
    assert_eq!(
        parse_report(b"state=done:app=codex"),
        ReportAction::Set(status(RootState::Done))
    );
    match parse_report(b"state=blocked:app=codex:kind=permission") {
        ReportAction::Set(s) => {
            assert_eq!(s.state, RootState::Blocked);
            assert_eq!(s.kind.as_deref(), Some("permission"));
        }
        other => panic!("expected Set, got {other:?}"),
    }
    assert_eq!(parse_report(b"state=clear"), ReportAction::Clear);
}

#[test]
fn a_codex_turn_stream_yields_its_reports_without_ever_seeing_a_query() {
    let sink: SharedWriter = Arc::new(Mutex::new(Box::new(std::io::sink())));
    let mut session = build_terminal_session(80, 24, None, None, sink);
    let stream: &[u8] = b"\x1b]7501;state=idle:app=codex\x1b\\\
\x1b]7501;state=working:app=codex\x1b\\\
\x1b]7501;state=done:app=codex\x1b\\\
\x1b]7501;state=idle:app=codex\x1b\\\
\x1b]7501;state=clear\x1b\\";
    let bodies = session.advance_bytes(stream);
    assert_eq!(
        bodies,
        vec![
            b"state=idle:app=codex".to_vec(),
            b"state=working:app=codex".to_vec(),
            b"state=done:app=codex".to_vec(),
            b"state=idle:app=codex".to_vec(),
            b"state=clear".to_vec(),
        ]
    );
    assert!(!session.take_query_seen());
}

#[test]
fn an_unsolicited_working_to_done_records_the_codex_group_as_turn_owner() {
    let owner = osc_turn_owner(
        &change(Some(RootState::Working), Some(RootState::Done)),
        Some(CODEX_GROUP),
        Some(SHELL_PID),
        true,
    );
    assert_eq!(owner, Some(TurnOwner::Group(CODEX_GROUP)));
}

#[test]
fn a_first_idle_report_is_not_a_turn_end_for_the_turn_owner_rule() {
    let owner = osc_turn_owner(
        &change(None, Some(RootState::Idle)),
        Some(CODEX_GROUP),
        Some(SHELL_PID),
        true,
    );
    assert_eq!(owner, None);
}
