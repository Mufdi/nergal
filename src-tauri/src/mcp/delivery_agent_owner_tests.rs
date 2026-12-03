use super::{foreign_reader_gate, wake_ready};
use crate::agents::state::{OwnerIdentity, TurnOwner};
use crate::platform_proc::GroupMember;

const AGENT: i32 = 801;
const SHELL: i32 = 500;
const VIM: i32 = 950;
const DOCTOR: i32 = 960;
const TTY: &str = "/dev/pts/9";

struct Probe {
    foreground: i32,
    canonical: bool,
    leader_start: u64,
}

fn probe(foreground: i32) -> Probe {
    Probe {
        foreground,
        canonical: false,
        leader_start: 10,
    }
}

fn wake_allowed(owner: i32, p: &Probe) -> bool {
    let group = u32::try_from(p.foreground).unwrap();
    let identity = OwnerIdentity {
        leader_start: Some(10),
        agent_pids: vec![u32::try_from(owner).unwrap()],
    };
    let members = vec![GroupMember {
        pid: group,
        pgrp: group,
        stdin_target: Some(TTY.to_string()),
    }];
    wake_ready(
        Some(TurnOwner::Group(owner)),
        Some(p.foreground),
        Some(p.canonical),
        true,
        true,
    ) && foreign_reader_gate(
        Some(&identity),
        group,
        Some(p.leader_start),
        Some(TTY),
        Ok(members),
    )
}

#[test]
fn a_wake_is_allowed_only_while_the_recorded_agent_owner_itself_holds_a_raw_terminal() {
    let cases: [(&str, i32, Probe, bool); 6] = [
        ("shell in the foreground", AGENT, probe(SHELL), false),
        (
            "terminal still canonical",
            AGENT,
            Probe {
                canonical: true,
                ..probe(AGENT)
            },
            false,
        ),
        ("agent ready", AGENT, probe(AGENT), true),
        (
            "another program in the foreground",
            AGENT,
            probe(VIM),
            false,
        ),
        (
            "a claude command after the agent was killed",
            AGENT,
            Probe {
                leader_start: 77,
                ..probe(DOCTOR)
            },
            false,
        ),
        ("a suspended and resumed agent", AGENT, probe(AGENT), true),
    ];
    for (name, owner, p, expected) in cases {
        assert_eq!(wake_allowed(owner, &p), expected, "{name}");
    }
}
