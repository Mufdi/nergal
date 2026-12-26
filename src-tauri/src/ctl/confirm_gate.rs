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
    switch_cooldown: Option<Cooldown>,
    destructive_per_caller: HashMap<String, u32>,
    destructive_cooldown: HashMap<String, Cooldown>,
    total: u32,
}

#[derive(Clone, Copy)]
struct Cooldown {
    until: Instant,
    ending: &'static str,
}

impl Cooldown {
    fn refusal(self, dialog: &str, now: Instant) -> CtlError {
        let left = self.until.saturating_duration_since(now);
        let secs = left.as_secs() + u64::from(left.subsec_nanos() > 0);
        CtlError::new(
            "confirmation_cooldown",
            format!("{dialog} {}; retry in {secs} s", self.ending),
        )
    }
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
                if let Some(cooldown) = inner.switch_cooldown.filter(|c| now < c.until) {
                    return Err(cooldown.refusal("the last dialog to turn a switch on", now));
                }
                inner.switch_pending = true;
            }
            ConfirmKind::Destructive => {
                inner.destructive_cooldown.retain(|_, c| now < c.until);
                if let Some(cooldown) = inner.destructive_cooldown.get(caller_key) {
                    return Err(
                        cooldown.refusal("the last confirmation dialog of this caller", now)
                    );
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
        let ending = match outcome {
            ConfirmOutcome::Deny => "was denied",
            ConfirmOutcome::TimedOut => "was not answered",
            ConfirmOutcome::Cancelled => "was closed because the command stopped waiting",
            ConfirmOutcome::Allow | ConfirmOutcome::Unavailable => return,
        };
        let mut inner = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
        match self.kind {
            ConfirmKind::Switch => {
                inner.switch_cooldown = Some(Cooldown {
                    until: now + SWITCH_COOLDOWN,
                    ending,
                });
            }
            ConfirmKind::Destructive => {
                let until = now + self.destructive_cooldown;
                inner
                    .destructive_cooldown
                    .insert(self.caller_key.clone(), Cooldown { until, ending });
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

#[cfg(test)]
#[path = "confirm_gate_reason_tests.rs"]
mod reason_tests;
