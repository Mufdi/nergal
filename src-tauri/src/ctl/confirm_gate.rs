use std::time::Instant;

use super::CtlError;
use super::host::ConfirmOutcome;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfirmKind {
    Switch,
    Destructive,
}

#[derive(Default)]
pub struct ConfirmGate {
    _state: (),
}

#[must_use]
pub struct ConfirmPermit {
    _state: (),
}

impl ConfirmGate {
    pub fn admit(
        &self,
        _kind: ConfirmKind,
        _caller_key: &str,
        _now: Instant,
    ) -> Result<ConfirmPermit, CtlError> {
        unimplemented!("agent-control-foundation 3.7: caps, cooldown, RAII permit")
    }
}

impl ConfirmPermit {
    pub fn finish(self, _outcome: ConfirmOutcome, _now: Instant) {
        unimplemented!(
            "agent-control-foundation 3.7: arm the switch cooldown after Deny, TimedOut, Cancelled"
        )
    }
}

#[cfg(test)]
#[path = "confirm_gate_tests.rs"]
mod tests;
