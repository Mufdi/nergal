use std::marker::PhantomData;
use std::sync::Arc;
use std::time::{Duration, Instant};

use tokio::sync::watch;

pub const INDICATOR_TAIL: Duration = Duration::from_secs(3);
pub const LEASE_IDLE: Duration = Duration::from_secs(60);

pub trait Clock: Send + Sync {
    fn now(&self) -> Instant;
}

/// Follows tokio's clock so a paused-time test moves the indicator and the lease timers too.
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> Instant {
        tokio::time::Instant::now().into_std()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Indicator {
    Idle,
    Active,
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct TickReport {
    pub idle: Vec<String>,
    pub release: Vec<(String, String)>,
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct StopReport {
    pub release: Vec<(String, String)>,
}

pub struct Admission {
    pub generation: u64,
    pub rx: watch::Receiver<u64>,
}

#[allow(dead_code)]
pub struct BrowserAgentAccess {
    clock: Arc<dyn Clock>,
}

impl Default for BrowserAgentAccess {
    fn default() -> Self {
        Self::new()
    }
}

impl BrowserAgentAccess {
    pub fn new() -> Self {
        Self::with_clock(Arc::new(SystemClock))
    }

    pub fn with_clock(clock: Arc<dyn Clock>) -> Self {
        Self { clock }
    }

    pub fn is_on(&self, _session: &str) -> bool {
        false
    }

    pub fn grant(&self, _session: &str) {}

    pub fn remove(&self, _session: &str) {}

    pub fn revoke(&self, _session: &str) -> StopReport {
        StopReport::default()
    }

    pub fn admit(&self, _session: &str) -> Option<Admission> {
        None
    }

    pub fn begin(&self, _session: &str, _tab: Option<&str>) -> ActionGuard<'_> {
        ActionGuard {
            access: PhantomData,
        }
    }

    pub fn acting_tab(&self, _session: &str, _now: Instant) -> Option<String> {
        None
    }

    pub fn indicator(&self, _session: &str, _now: Instant) -> Indicator {
        Indicator::Idle
    }

    pub fn active_sessions(&self, _now: Instant) -> Vec<String> {
        Vec::new()
    }

    pub fn tick(&self, _now: Instant) -> TickReport {
        TickReport::default()
    }

    pub fn now(&self) -> Instant {
        self.clock.now()
    }
}

pub struct ActionGuard<'a> {
    access: PhantomData<&'a BrowserAgentAccess>,
}

impl Drop for ActionGuard<'_> {
    fn drop(&mut self) {}
}

impl ActionGuard<'_> {
    pub fn retarget(&self, _tab: &str) {}
}
