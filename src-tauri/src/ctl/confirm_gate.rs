use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use super::CtlError;
use super::host::ConfirmOutcome;

const MAX_PENDING: u32 = 4;
const SWITCH_COOLDOWN: Duration = Duration::from_secs(60);
const DESTRUCTIVE_COOLDOWN: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfirmKind {
    Switch,
    Destructive,
}

#[derive(Default)]
struct Inner {
    switch_pending: bool,
    cooldown_until: Option<Instant>,
    destructive_per_caller: HashMap<String, u32>,
    destructive_cooldown: HashMap<String, Instant>,
    total: u32,
}

/// Bounds the dialogs agents can raise: a flood of them would exhaust the
/// connection permits and bury the user's real prompts.
pub struct ConfirmGate {
    inner: Arc<Mutex<Inner>>,
    destructive_cooldown: Duration,
}

impl Default for ConfirmGate {
    fn default() -> Self {
        Self {
            inner: Arc::default(),
            destructive_cooldown: DESTRUCTIVE_COOLDOWN,
        }
    }
}

#[must_use]
pub struct ConfirmPermit {
    inner: Arc<Mutex<Inner>>,
    kind: ConfirmKind,
    caller_key: String,
    destructive_cooldown: Duration,
}

fn pending() -> CtlError {
    CtlError::new(
        "confirmation_pending",
        "another confirmation is already waiting for the user",
    )
}

impl ConfirmGate {
    #[cfg(test)]
    pub fn with_destructive_cooldown(destructive_cooldown: Duration) -> Self {
        Self {
            destructive_cooldown,
            ..Self::default()
        }
    }

    pub fn admit(
        &self,
        kind: ConfirmKind,
        caller_key: &str,
        now: Instant,
    ) -> Result<ConfirmPermit, CtlError> {
        let mut inner = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
        if inner.total >= MAX_PENDING {
            return Err(pending());
        }
        match kind {
            ConfirmKind::Switch => {
                if inner.switch_pending {
                    return Err(pending());
                }
                if inner.cooldown_until.is_some_and(|until| now < until) {
                    return Err(CtlError::new(
                        "confirmation_cooldown",
                        "a recent request to turn a switch on was not allowed; wait before asking again",
                    ));
                }
                inner.switch_pending = true;
            }
            ConfirmKind::Destructive => {
                inner.destructive_cooldown.retain(|_, until| now < *until);
                if inner.destructive_cooldown.contains_key(caller_key) {
                    return Err(CtlError::new(
                        "confirmation_cooldown",
                        "a recent sensitive call from this caller was not allowed; wait before asking again",
                    ));
                }
                if inner
                    .destructive_per_caller
                    .get(caller_key)
                    .is_some_and(|held| *held >= 1)
                {
                    return Err(pending());
                }
                *inner
                    .destructive_per_caller
                    .entry(caller_key.to_string())
                    .or_default() += 1;
            }
        }
        inner.total += 1;
        Ok(ConfirmPermit {
            inner: self.inner.clone(),
            kind,
            caller_key: caller_key.to_string(),
            destructive_cooldown: self.destructive_cooldown,
        })
    }
}

impl ConfirmPermit {
    /// `Unavailable` means nothing was shown, so it starts no cooldown.
    pub fn finish(self, outcome: ConfirmOutcome, now: Instant) {
        if !matches!(
            outcome,
            ConfirmOutcome::Deny | ConfirmOutcome::TimedOut | ConfirmOutcome::Cancelled
        ) {
            return;
        }
        let mut inner = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
        match self.kind {
            ConfirmKind::Switch => inner.cooldown_until = Some(now + SWITCH_COOLDOWN),
            ConfirmKind::Destructive => {
                inner
                    .destructive_cooldown
                    .insert(self.caller_key.clone(), now + self.destructive_cooldown);
            }
        }
    }
}

impl Drop for ConfirmPermit {
    fn drop(&mut self) {
        let mut inner = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
        inner.total = inner.total.saturating_sub(1);
        match self.kind {
            ConfirmKind::Switch => inner.switch_pending = false,
            ConfirmKind::Destructive => {
                if let Some(held) = inner.destructive_per_caller.get_mut(&self.caller_key) {
                    *held = held.saturating_sub(1);
                    if *held == 0 {
                        inner.destructive_per_caller.remove(&self.caller_key);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "confirm_gate_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "confirm_gate_destructive_cooldown_tests.rs"]
mod destructive_cooldown_tests;
