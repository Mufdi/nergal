use serde_json::Value;

use super::CtlError;
use super::registry::CommandSpec;
use crate::config::AgentControlConfig;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Confirmation {
    NotNeeded,
    Confirmed,
    Denied,
    TimedOut,
    FreeMode,
    Cancelled,
    Unavailable,
}

impl Confirmation {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotNeeded => "not_needed",
            Self::Confirmed => "confirmed",
            Self::Denied => "denied",
            Self::TimedOut => "timed_out",
            Self::FreeMode => "free_mode",
            Self::Cancelled => "cancelled",
            Self::Unavailable => "unavailable",
        }
    }
}

#[derive(Debug, PartialEq)]
pub enum Decision {
    Refuse(CtlError),
    Run {
        destructive: bool,
        confirm: bool,
        confirmation_if_run: Confirmation,
    },
}

pub fn decide(_spec: &CommandSpec, _args: &Value, _cfg: AgentControlConfig) -> Decision {
    unimplemented!("agent-control-foundation 3.7: switch state x destructive rule")
}

#[cfg(test)]
#[path = "authorize_tests.rs"]
mod tests;
