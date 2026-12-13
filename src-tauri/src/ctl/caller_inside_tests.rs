use super::*;
use crate::agents::AgentId;
use crate::mcp::CallerKind;
use std::collections::HashMap;

#[derive(Default)]
pub(crate) struct Sys {
    pub parents: HashMap<u32, u32>,
    pub exes: HashMap<u32, String>,
    pub paths: HashMap<u32, String>,
    pub cgroups: HashMap<u32, String>,
    pub ttys: HashMap<u32, u64>,
    pub starts: HashMap<u32, u64>,
    pub own: u32,
}

impl ProcInfo for Sys {
    fn ancestors(&self, pid: u32, depth: usize) -> Vec<u32> {
        let mut chain = Vec::new();
        let mut current = pid;
        while chain.len() < depth {
            match self.parents.get(&current) {
                Some(parent) if *parent > 1 => {
                    chain.push(*parent);
                    current = *parent;
                }
                _ => break,
            }
        }
        chain
    }

    fn exe_name(&self, pid: u32) -> Option<String> {
        self.exes.get(&pid).cloned()
    }

    fn start_time(&self, pid: u32) -> Option<u64> {
        self.starts.get(&pid).copied()
    }

    fn cgroup(&self, pid: u32) -> Option<String> {
        self.cgroups.get(&pid).cloned()
    }

    fn tty_nr(&self, pid: u32) -> Option<u64> {
        self.ttys.get(&pid).copied()
    }

    fn exe_path(&self, pid: u32) -> Option<String> {
        self.paths.get(&pid).cloned()
    }

    fn parent(&self, pid: u32) -> Option<u32> {
        self.parents.get(&pid).copied()
    }

    fn own_pid(&self) -> u32 {
        self.own
    }
}

const NERGAL_CGROUP: &str = "0::/user.slice/app-nergal.scope";

fn agents_with_shell(shell: u32) -> AgentRuntimeState {
    let agents = AgentRuntimeState::bootstrap().unwrap();
    let _ = AgentId::claude_code();
    agents.mark_live("S9", "pty-1");
    agents.set_shell_pid("S9", "pty-1", shell);
    agents
}

fn escaped_peer() -> Sys {
    let mut sys = Sys {
        own: 1,
        ..Sys::default()
    };
    sys.cgroups.insert(1, NERGAL_CGROUP.into());
    sys.parents.insert(5000, 6000);
    sys.parents.insert(6000, 1);
    sys.exes.insert(5000, "nergal".into());
    sys.exes.insert(6000, "zsh".into());
    sys.paths.insert(6000, "/tmp/zsh".into());
    sys.starts.insert(5000, 77);
    sys.cgroups.insert(5000, NERGAL_CGROUP.into());
    sys.cgroups.insert(6000, NERGAL_CGROUP.into());
    sys
}

#[test]
fn a_reparented_peer_in_the_nergal_cgroup_is_never_labeled_external() {
    let agents = agents_with_shell(300);

    let caller = classify_caller(
        &agents,
        None,
        Some(5000),
        Some(77),
        &escaped_peer(),
        &|_| None,
    );

    assert!(
        caller.label.starts_with("unattributed (inside Nergal)"),
        "{}",
        caller.label
    );
    assert!(caller.is_unattributed());
    assert!(!caller.label.contains("external"));
    assert_eq!(caller.kind(), CallerKind::External);
}

#[test]
fn an_unattributed_caller_has_its_own_key_apart_from_the_real_terminal() {
    let agents = agents_with_shell(300);

    let inside = classify_caller(
        &agents,
        None,
        Some(5000),
        Some(77),
        &escaped_peer(),
        &|_| None,
    );
    let outside = CallerInfo::new(None, "external: zsh (pid 4242)", Some(4242));

    assert_eq!(inside.key(), "unattributed");
    assert_eq!(outside.key(), "external");
}

#[test]
fn a_peer_on_a_nergal_pty_is_unattributed_even_in_another_cgroup() {
    let agents = agents_with_shell(300);
    let mut sys = escaped_peer();
    sys.cgroups
        .insert(5000, "0::/user.slice/other.scope".into());
    sys.ttys.insert(5000, 34_816);
    sys.ttys.insert(300, 34_816);

    let caller = classify_caller(&agents, None, Some(5000), Some(77), &sys, &|_| None);

    assert!(caller.is_unattributed(), "{}", caller.label);
}

#[test]
fn a_terminal_outside_nergal_stays_external() {
    let agents = agents_with_shell(300);
    let mut sys = escaped_peer();
    sys.cgroups
        .insert(5000, "0::/user.slice/gnome-terminal.scope".into());
    sys.ttys.insert(5000, 34_817);
    sys.ttys.insert(300, 34_816);
    sys.parents.insert(6000, 4242);
    sys.parents.insert(4242, 1);
    sys.exes.insert(6000, "zsh".into());

    let caller = classify_caller(&agents, None, Some(5000), Some(77), &sys, &|_| None);

    assert!(!caller.is_unattributed());
    assert_eq!(caller.key(), "external");
}

#[test]
fn a_wrapper_named_nergal_in_the_cgroup_is_still_unattributed() {
    let agents = agents_with_shell(300);
    let mut sys = escaped_peer();
    sys.exes.insert(6000, "nergal".into());

    let caller = classify_caller(&agents, None, Some(5000), Some(77), &sys, &|_| None);

    assert!(caller.is_unattributed());
}

#[test]
fn the_label_shows_the_full_exe_path() {
    let agents = agents_with_shell(300);

    let caller = classify_caller(
        &agents,
        None,
        Some(5000),
        Some(77),
        &escaped_peer(),
        &|_| None,
    );

    assert!(caller.label.contains("/tmp/zsh"), "{}", caller.label);
}

#[test]
fn an_orphan_chain_is_recognized_by_a_parent_of_pid_1_or_a_user_manager() {
    let mut sys = escaped_peer();
    assert!(is_orphan_chain(5000, &sys));

    sys.parents.insert(6000, 800);
    sys.parents.insert(800, 1);
    sys.exes.insert(800, "systemd".into());
    assert!(is_orphan_chain(5000, &sys));

    sys.exes.insert(800, "zsh".into());
    assert!(!is_orphan_chain(5000, &sys));
}
