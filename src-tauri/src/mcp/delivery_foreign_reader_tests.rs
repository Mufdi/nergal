use super::foreign_reader_gate;
use crate::agents::state::OwnerIdentity;
use crate::platform_proc::GroupMember;

const GROUP: u32 = 700;
const TTY: &str = "/dev/pts/9";

fn identity(start: Option<u64>) -> OwnerIdentity {
    OwnerIdentity {
        leader_start: start,
        agent_pids: vec![GROUP],
    }
}

fn member(pid: u32, stdin: &str) -> GroupMember {
    GroupMember {
        pid,
        pgrp: GROUP,
        stdin_target: Some(stdin.to_string()),
    }
}

fn gate(
    identity: Option<&OwnerIdentity>,
    current_start: Option<u64>,
    tty: Option<&str>,
    members: std::io::Result<Vec<GroupMember>>,
) -> bool {
    foreign_reader_gate(identity, GROUP, current_start, tty, members)
}

#[test]
fn an_idle_agent_alone_on_the_terminal_is_ready() {
    let members = vec![member(GROUP, TTY), member(701, "pipe:[5]")];
    assert!(gate(
        Some(&identity(Some(10))),
        Some(10),
        Some(TTY),
        Ok(members)
    ));
}

#[test]
fn an_editor_child_of_the_agent_on_the_terminal_withholds_the_wake() {
    let members = vec![member(GROUP, TTY), member(702, TTY)];
    assert!(!gate(
        Some(&identity(Some(10))),
        Some(10),
        Some(TTY),
        Ok(members)
    ));
}

#[test]
fn a_recycled_leader_pid_withholds_the_wake() {
    let members = vec![member(GROUP, TTY)];
    assert!(!gate(
        Some(&identity(Some(10))),
        Some(11),
        Some(TTY),
        Ok(members)
    ));
}

#[test]
fn unreadable_state_withholds_the_wake() {
    let denied = || std::io::Error::from(std::io::ErrorKind::PermissionDenied);
    let ok = || Ok(vec![member(GROUP, TTY)]);
    let withheld = [
        gate(
            Some(&identity(Some(10))),
            Some(10),
            Some(TTY),
            Err(denied()),
        ),
        gate(Some(&identity(Some(10))), Some(10), None, ok()),
        gate(None, Some(10), Some(TTY), ok()),
        gate(Some(&identity(None)), None, Some(TTY), ok()),
        gate(Some(&identity(Some(10))), None, Some(TTY), ok()),
    ];
    assert_eq!(withheld, [false; 5]);
}
