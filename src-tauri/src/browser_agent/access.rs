use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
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

struct SessionState {
    on: bool,
    generation: u64,
    tx: watch::Sender<u64>,
    in_flight: u32,
    last_end: Option<Instant>,
    acting: Option<String>,
    idle_pending: bool,
    leases: HashMap<String, Instant>,
}

impl SessionState {
    fn new() -> Self {
        let (tx, _) = watch::channel(0);
        Self {
            on: false,
            generation: 0,
            tx,
            in_flight: 0,
            last_end: None,
            acting: None,
            idle_pending: false,
            leases: HashMap::new(),
        }
    }

    fn active(&self, now: Instant) -> bool {
        self.in_flight > 0
            || self
                .last_end
                .is_some_and(|end| now.saturating_duration_since(end) <= INDICATOR_TAIL)
    }
}

/// The permission and the in-flight bookkeeping of every session. It stays in memory on purpose:
/// a restart returns every session to off.
pub struct BrowserAgentAccess {
    clock: Arc<dyn Clock>,
    sessions: Mutex<HashMap<String, SessionState>>,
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
        Self {
            clock,
            sessions: Mutex::new(HashMap::new()),
        }
    }

    fn with<T>(&self, update: impl FnOnce(&mut HashMap<String, SessionState>) -> T) -> T {
        update(&mut self.sessions.lock().unwrap_or_else(PoisonError::into_inner))
    }

    pub fn is_on(&self, session: &str) -> bool {
        self.with(|sessions| sessions.get(session).is_some_and(|state| state.on))
    }

    pub fn grant(&self, session: &str) {
        self.with(|sessions| {
            sessions
                .entry(session.to_string())
                .or_insert_with(SessionState::new)
                .on = true;
        });
    }

    /// Check and set under one lock: a Stop that lands between a separate `is_on` and `grant`
    /// could otherwise be overwritten without a dialog.
    pub fn grant_if(&self, session: &str, confirmed: bool) -> bool {
        self.with(|sessions| {
            let state = sessions
                .entry(session.to_string())
                .or_insert_with(SessionState::new);
            if state.on {
                return true;
            }
            state.on = confirmed;
            confirmed
        })
    }

    pub fn remove(&self, session: &str) {
        self.with(|sessions| {
            sessions.remove(session);
        });
    }

    /// The only way to turn a permission off. Bumping the generation is what ends a call that
    /// already holds an `Admission`, whatever it is awaiting.
    pub fn revoke(&self, session: &str) -> StopReport {
        self.with(|sessions| {
            let Some(state) = sessions.get_mut(session) else {
                return StopReport::default();
            };
            state.on = false;
            state.generation += 1;
            state.tx.send_replace(state.generation);
            state.in_flight = 0;
            state.last_end = None;
            state.acting = None;
            state.idle_pending = false;
            let mut release: Vec<(String, String)> = state
                .leases
                .drain()
                .map(|(tab, _)| (session.to_string(), tab))
                .collect();
            release.sort();
            StopReport { release }
        })
    }

    pub fn admit(&self, session: &str) -> Option<Admission> {
        self.with(|sessions| {
            let state = sessions.get(session).filter(|state| state.on)?;
            Some(Admission {
                generation: state.generation,
                rx: state.tx.subscribe(),
            })
        })
    }

    pub fn begin(&self, session: &str, tab: Option<&str>) -> ActionGuard<'_> {
        let now = self.clock.now();
        let generation = self.with(|sessions| {
            let state = sessions
                .entry(session.to_string())
                .or_insert_with(SessionState::new);
            state.in_flight += 1;
            state.idle_pending = false;
            if let Some(tab) = tab {
                state.acting = Some(tab.to_string());
                state.leases.insert(tab.to_string(), now);
            }
            state.generation
        });
        ActionGuard {
            access: self,
            session: session.to_string(),
            generation,
        }
    }

    /// Refreshes the lease of `tab` only while `generation` is still the live one. A Stop that
    /// landed after the admission has already drained the leases, so the caller that just took
    /// the host lease must give it back when this returns false.
    pub fn confirm_lease(&self, session: &str, tab: &str, generation: u64) -> bool {
        let now = self.clock.now();
        self.with(|sessions| {
            let Some(state) = sessions
                .get_mut(session)
                .filter(|state| state.on && state.generation == generation)
            else {
                return false;
            };
            state.leases.insert(tab.to_string(), now);
            true
        })
    }

    pub fn forget_tab(&self, session: &str, tab: &str) {
        self.with(|sessions| {
            let Some(state) = sessions.get_mut(session) else {
                return;
            };
            if state.acting.as_deref() == Some(tab) {
                state.acting = None;
            }
            state.leases.remove(tab);
        });
    }

    pub fn acting_tab(&self, session: &str, now: Instant) -> Option<String> {
        self.with(|sessions| {
            let state = sessions.get(session)?;
            state.active(now).then(|| state.acting.clone()).flatten()
        })
    }

    /// The tab of an action that has not ended; the 3 s indicator tail does not count.
    pub fn in_flight_tab(&self, session: &str) -> Option<String> {
        self.with(|sessions| {
            let state = sessions.get(session)?;
            (state.in_flight > 0)
                .then(|| state.acting.clone())
                .flatten()
        })
    }

    pub fn indicator(&self, session: &str, now: Instant) -> Indicator {
        let active = self.with(|sessions| sessions.get(session).is_some_and(|s| s.active(now)));
        if active {
            Indicator::Active
        } else {
            Indicator::Idle
        }
    }

    pub fn active_sessions(&self, now: Instant) -> Vec<String> {
        self.with(|sessions| {
            let mut active: Vec<String> = sessions
                .iter()
                .filter(|(_, state)| state.active(now))
                .map(|(session, _)| session.clone())
                .collect();
            active.sort();
            active
        })
    }

    /// Whether another `tick` can still report something, so the host timer knows when to sleep.
    pub fn has_pending(&self) -> bool {
        self.with(|sessions| {
            sessions
                .values()
                .any(|state| state.in_flight > 0 || state.idle_pending || !state.leases.is_empty())
        })
    }

    pub fn tick(&self, now: Instant) -> TickReport {
        self.with(|sessions| {
            let mut report = TickReport::default();
            for (session, state) in sessions.iter_mut() {
                if state.in_flight > 0 {
                    continue;
                }
                if state.idle_pending && !state.active(now) {
                    state.idle_pending = false;
                    report.idle.push(session.clone());
                }
                let expired: Vec<String> = state
                    .leases
                    .iter()
                    .filter(|(_, last)| now.saturating_duration_since(**last) >= LEASE_IDLE)
                    .map(|(tab, _)| tab.clone())
                    .collect();
                for tab in expired {
                    state.leases.remove(&tab);
                    report.release.push((session.clone(), tab));
                }
            }
            report.idle.sort();
            report.release.sort();
            report
        })
    }

    pub fn now(&self) -> Instant {
        self.clock.now()
    }
}

pub struct ActionGuard<'a> {
    access: &'a BrowserAgentAccess,
    session: String,
    generation: u64,
}

impl Drop for ActionGuard<'_> {
    fn drop(&mut self) {
        let now = self.access.clock.now();
        self.access.with(|sessions| {
            let Some(state) = sessions.get_mut(&self.session) else {
                return;
            };
            if state.generation != self.generation {
                return;
            }
            state.in_flight = state.in_flight.saturating_sub(1);
            state.last_end = Some(now);
            state.idle_pending = true;
            if let Some(tab) = state.acting.clone() {
                state.leases.insert(tab, now);
            }
        });
    }
}

impl ActionGuard<'_> {
    /// For a tab the action itself creates, so a dialog its first load raises is already held.
    pub fn retarget(&self, tab: &str) {
        let now = self.access.clock.now();
        self.access.with(|sessions| {
            if let Some(state) = sessions.get_mut(&self.session)
                && state.generation == self.generation
            {
                state.acting = Some(tab.to_string());
                state.leases.insert(tab.to_string(), now);
            }
        });
    }
}
