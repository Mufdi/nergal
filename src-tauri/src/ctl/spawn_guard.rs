use std::time::Instant;

pub const DEFAULT_AGENT_WORKTREE_CAP: u32 = 8;
pub const MIN_FREE_DISK: u64 = 2 * 1024 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpawnKind {
    Create,
    Resume,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpawnLimit {
    WorktreeCap,
    LowDisk,
    Rate,
    CountUnavailable,
}

#[derive(Default)]
pub struct SpawnGuard {
    _state: (),
}

#[must_use]
#[derive(Debug)]
pub struct SpawnTicket {
    _state: (),
}

pub struct SpawnRequest<'a> {
    pub caller_key: &'a str,
    pub workspace_id: &'a str,
    pub kind: SpawnKind,
    pub free_disk: u64,
    pub worktree_count: Option<usize>,
    pub soft_cap: u32,
    pub now: Instant,
}

impl SpawnGuard {
    pub fn check(&self, _req: &SpawnRequest<'_>) -> Result<(), SpawnLimit> {
        unimplemented!("agent-control-foundation 3.7: limits without taking a ticket")
    }

    pub fn try_acquire(&self, _req: &SpawnRequest<'_>) -> Result<SpawnTicket, SpawnLimit> {
        unimplemented!("agent-control-foundation 3.7: limits plus an RAII in-flight ticket")
    }

    pub fn in_flight(&self, _caller_key: &str) -> usize {
        unimplemented!("agent-control-foundation 3.7: tickets held by the caller key")
    }
}

#[cfg(test)]
#[path = "spawn_guard_tests.rs"]
mod tests;
