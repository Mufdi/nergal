use super::*;
use crate::ctl::fake_host::FakeProc;

#[test]
fn the_description_names_the_peer_and_the_first_foreign_ancestor() {
    let mut proc = FakeProc::default();
    proc.exes.insert(5000, "nergal".into());
    proc.exes.insert(4999, "nergal".into());
    proc.exes.insert(4242, "zsh".into());
    proc.chains.insert(5000, vec![4999, 4242]);

    assert_eq!(
        peer_description(5000, &proc),
        "pid 5000, exe nergal, via zsh (pid 4242)"
    );
}

#[test]
fn an_unknown_peer_still_records_its_pid() {
    assert_eq!(peer_description(77, &FakeProc::default()), "pid 77, exe ?");
}

#[test]
fn a_peer_seen_at_connect_time_is_described_in_full() {
    let mut proc = FakeProc::default();
    proc.exes.insert(5000, "nergal".into());
    proc.starts.insert(5000, 77);

    assert_eq!(
        connection_peer(5000, Some(77), &proc),
        "pid 5000, exe nergal"
    );
}

#[test]
fn a_reused_or_unverifiable_pid_is_never_described_as_a_process() {
    let mut proc = FakeProc::default();
    proc.exes.insert(5000, "someone-else".into());
    proc.starts.insert(5000, 99);

    assert_eq!(
        connection_peer(5000, Some(77), &proc),
        "pid 5000 (unverified)"
    );
    assert_eq!(connection_peer(5000, None, &proc), "pid 5000 (unverified)");
}
