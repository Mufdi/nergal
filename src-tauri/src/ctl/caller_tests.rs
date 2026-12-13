use super::*;
use crate::agents::AgentId;
use crate::ctl::fake_host::FakeProc;
use crate::mcp::CallerKind;

fn proc_with(chain: &[(u32, &str)], start: Option<u64>) -> FakeProc {
    let mut proc = FakeProc::default();
    let pids: Vec<u32> = chain.iter().map(|(pid, _)| *pid).collect();
    for (at, (pid, exe)) in chain.iter().enumerate() {
        proc.exes.insert(*pid, (*exe).to_string());
        proc.chains.insert(*pid, pids[at + 1..].to_vec());
    }
    if let Some(start) = start {
        proc.starts.insert(5000, start);
    }
    proc
}

fn no_name(_: &str) -> Option<String> {
    None
}

#[test]
fn an_external_terminal_is_labeled_with_its_first_foreign_process() {
    let proc = proc_with(&[(5000, "nergal"), (4242, "zsh"), (1, "systemd")], Some(77));

    assert_eq!(
        external_label(5000, Some(77), &proc),
        "external: zsh (pid 4242)"
    );
}

#[test]
fn a_chain_of_only_nergal_processes_is_a_bare_external() {
    let proc = proc_with(&[(5000, "nergal"), (4999, "nergal")], Some(77));

    assert_eq!(external_label(5000, Some(77), &proc), "external (pid 5000)");
}

#[test]
fn a_reused_peer_pid_is_not_labeled() {
    let proc = proc_with(&[(5000, "nergal"), (4242, "zsh")], Some(78));

    assert_eq!(external_label(5000, Some(77), &proc), "external (pid 5000)");
}

#[test]
fn a_peer_that_is_not_nergal_is_labeled_with_itself() {
    let proc = proc_with(&[(5000, "python3"), (4242, "zsh")], Some(77));

    assert_eq!(
        external_label(5000, Some(77), &proc),
        "external: python3 (pid 5000)"
    );
}

#[test]
fn the_no_proc_fallback_yields_a_bare_external() {
    assert_eq!(external_label(5000, None, &NoProc), "external (pid 5000)");
}

fn live_agents() -> AgentRuntimeState {
    let agents = AgentRuntimeState::bootstrap().unwrap();
    agents.register_session("S9", AgentId::new("claude-code").unwrap());
    agents.mark_live("S9", "pty-1");
    agents.set_shell_pid("S9", "pty-1", 300);
    agents
}

#[test]
fn a_mismatching_hint_is_an_unverified_session_never_external() {
    let agents = live_agents();
    let proc = proc_with(&[(5000, "nergal"), (300, "zsh"), (1, "systemd")], Some(77));

    let caller = classify_caller(&agents, None, Some(5000), Some(77), &proc, &|id| {
        (id == "S9").then(|| "api-fix".to_string())
    });

    assert_eq!(caller.kind(), CallerKind::Session);
    assert_eq!(caller.label, "unverified: api-fix");
    assert_eq!(caller.key(), "S9");
}

#[test]
fn a_resolved_session_is_labeled_with_its_name() {
    let agents = live_agents();
    let proc = proc_with(&[(5000, "nergal"), (300, "zsh")], Some(77));

    let caller = classify_caller(
        &agents,
        Some("S9".into()),
        Some(5000),
        Some(77),
        &proc,
        &|_| Some("api-fix".into()),
    );

    assert_eq!(caller.kind(), CallerKind::Session);
    assert_eq!(caller.label, "api-fix");
}

#[test]
fn an_unidentified_peer_is_external() {
    let agents = live_agents();
    let proc = proc_with(&[(5000, "nergal"), (4242, "zsh")], Some(77));

    let caller = classify_caller(&agents, None, Some(5000), Some(77), &proc, &no_name);

    assert_eq!(caller.kind(), CallerKind::External);
    assert_eq!(caller.label, "external: zsh (pid 4242)");
}

#[test]
fn ancestor_session_ignores_the_hint_and_needs_a_live_shell() {
    let agents = live_agents();

    assert_eq!(
        agents.ancestor_session(&[5000, 300, 1]),
        Some("S9".to_string())
    );
    assert_eq!(agents.ancestor_session(&[5000, 4242, 1]), None);
}
