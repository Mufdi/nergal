use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

pub const DEFAULT_AGENT_WORKTREE_CAP: u32 = 8;
pub const MIN_FREE_DISK: u64 = 2 * 1024 * 1024 * 1024;
const RATE_WINDOW: Duration = Duration::from_secs(60);
const RATE_MAX: usize = 6;
const IN_FLIGHT_MAX: usize = 2;
pub const AUTO_SESSIONS_MAX: usize = 10;
/// A built session needs time to show as live; until then it still holds its slot.
pub const AUTO_SESSION_GRACE: Duration = Duration::from_secs(120);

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutoDenied {
    Limit(SpawnLimit),
    Cap,
}

#[derive(Default)]
struct Inner {
    windows: HashMap<String, VecDeque<Instant>>,
    in_flight: HashMap<String, usize>,
    building: HashMap<String, usize>,
    auto_in_flight: usize,
    auto_sessions: HashMap<String, Instant>,
}

#[derive(Default)]
pub struct SpawnGuard {
    inner: Arc<Mutex<Inner>>,
}

/// Held for the whole build; dropping it frees the in-flight slot.
#[must_use]
#[derive(Debug)]
pub struct SpawnTicket {
    inner: Arc<Mutex<Inner>>,
    caller_key: String,
    workspace_id: String,
    creates_worktree: bool,
    auto: bool,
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

impl std::fmt::Debug for Inner {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SpawnGuardState")
    }
}

impl Inner {
    fn limit_for(&mut self, req: &SpawnRequest<'_>) -> Result<(), SpawnLimit> {
        if req.kind == SpawnKind::Create {
            let count = req.worktree_count.ok_or(SpawnLimit::CountUnavailable)?;
            let building = self.building.get(req.workspace_id).copied().unwrap_or(0);
            let cap = if req.soft_cap > 0 {
                req.soft_cap
            } else {
                DEFAULT_AGENT_WORKTREE_CAP
            } as usize;
            if count + building >= cap {
                return Err(SpawnLimit::WorktreeCap);
            }
            if req.free_disk != 0 && req.free_disk < MIN_FREE_DISK {
                return Err(SpawnLimit::LowDisk);
            }
        }
        let window = self.windows.entry(req.caller_key.to_string()).or_default();
        while window
            .front()
            .is_some_and(|at| req.now.saturating_duration_since(*at) >= RATE_WINDOW)
        {
            window.pop_front();
        }
        if window.len() >= RATE_MAX {
            return Err(SpawnLimit::Rate);
        }
        if self.in_flight.get(req.caller_key).copied().unwrap_or(0) >= IN_FLIGHT_MAX {
            return Err(SpawnLimit::Rate);
        }
        Ok(())
    }
}

impl SpawnGuard {
    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn check(&self, req: &SpawnRequest<'_>) -> Result<(), SpawnLimit> {
        self.lock().limit_for(req)
    }

    pub fn try_acquire(&self, req: &SpawnRequest<'_>) -> Result<SpawnTicket, SpawnLimit> {
        let mut inner = self.lock();
        inner.limit_for(req)?;
        Ok(self.issue(&mut inner, req, false))
    }

    /// Requests that skip the human gate also share one global budget, so a chain of
    /// sessions each reviving more sessions cannot fan out past it. A request over the
    /// budget goes to the gate.
    pub fn try_acquire_auto(
        &self,
        req: &SpawnRequest<'_>,
        is_live: &dyn Fn(&str) -> bool,
    ) -> Result<SpawnTicket, AutoDenied> {
        let mut inner = self.lock();
        inner.limit_for(req).map_err(AutoDenied::Limit)?;
        inner.auto_sessions.retain(|id, registered| {
            req.now.saturating_duration_since(*registered) < AUTO_SESSION_GRACE || is_live(id)
        });
        if inner.auto_in_flight + inner.auto_sessions.len() >= AUTO_SESSIONS_MAX {
            return Err(AutoDenied::Cap);
        }
        Ok(self.issue(&mut inner, req, true))
    }

    fn issue(&self, inner: &mut Inner, req: &SpawnRequest<'_>, auto: bool) -> SpawnTicket {
        if auto {
            inner.auto_in_flight += 1;
        }
        inner
            .windows
            .entry(req.caller_key.to_string())
            .or_default()
            .push_back(req.now);
        *inner
            .in_flight
            .entry(req.caller_key.to_string())
            .or_default() += 1;
        let creates_worktree = req.kind == SpawnKind::Create;
        if creates_worktree {
            *inner
                .building
                .entry(req.workspace_id.to_string())
                .or_default() += 1;
        }
        SpawnTicket {
            inner: self.inner.clone(),
            caller_key: req.caller_key.to_string(),
            workspace_id: req.workspace_id.to_string(),
            creates_worktree,
            auto,
        }
    }

    pub fn in_flight(&self, caller_key: &str) -> usize {
        self.lock().in_flight.get(caller_key).copied().unwrap_or(0)
    }
}

impl SpawnTicket {
    pub fn register_session(&self, session_id: &str) {
        if !self.auto {
            return;
        }
        self.inner
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .auto_sessions
            .insert(session_id.to_string(), Instant::now());
    }
}

impl Drop for SpawnTicket {
    fn drop(&mut self) {
        let mut inner = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
        let inner = &mut *inner;
        release(&mut inner.in_flight, &self.caller_key);
        if self.creates_worktree {
            release(&mut inner.building, &self.workspace_id);
        }
        if self.auto {
            inner.auto_in_flight = inner.auto_in_flight.saturating_sub(1);
        }
    }
}

fn release(map: &mut HashMap<String, usize>, key: &str) {
    if let Some(held) = map.get_mut(key) {
        *held = held.saturating_sub(1);
        if *held == 0 {
            map.remove(key);
        }
    }
}

#[cfg(test)]
#[path = "spawn_guard_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "spawn_guard_auto_cap_tests.rs"]
mod auto_cap_tests;
