use serde_json::Value;

use super::CtlError;
use super::registry::{CommandSpec, DestructiveRule};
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

pub(crate) const RUNS_WHILE_OFF: [&str; 4] = [
    "help",
    "agent-control.status",
    "agent-control.set",
    "browser.access-set",
];

pub fn decide(spec: &CommandSpec, args: &Value, cfg: AgentControlConfig) -> Decision {
    if !cfg.enabled && !RUNS_WHILE_OFF.contains(&spec.name) {
        return Decision::Refuse(
            CtlError::new(
                "agent_control_disabled",
                "agent control is off; the user can turn it on in Settings",
            )
            .with_hint("run `nergal ctl agent-control.set enabled=true` to ask the user"),
        );
    }

    if spec.name == "agent-control.set"
        && let Some(refusal) = refuse_switch_call(args, cfg)
    {
        return Decision::Refuse(refusal);
    }

    let destructive = match spec.destructive {
        DestructiveRule::Always => true,
        DestructiveRule::Never => false,
        DestructiveRule::Depends { predicate, .. } => predicate(args, &cfg),
    };

    // A switch-enabling call asks even in free mode: free mode must never be
    // able to grant itself or agent control.
    let always_asks = spec.name == "agent-control.set" && destructive;
    match (destructive, cfg.free_mode && !always_asks) {
        (false, _) => Decision::Run {
            destructive: false,
            confirm: false,
            confirmation_if_run: Confirmation::NotNeeded,
        },
        (true, true) => Decision::Run {
            destructive: true,
            confirm: false,
            confirmation_if_run: Confirmation::FreeMode,
        },
        (true, false) => Decision::Run {
            destructive: true,
            confirm: true,
            confirmation_if_run: Confirmation::Confirmed,
        },
    }
}

fn refuse_switch_call(args: &Value, cfg: AgentControlConfig) -> Option<CtlError> {
    let enabled = args.get("enabled").and_then(Value::as_bool);
    let free_mode = args.get("free_mode").and_then(Value::as_bool);
    if enabled.is_none() && free_mode.is_none() {
        return Some(CtlError::new(
            "invalid_args",
            "pass `enabled`, `free_mode` or both",
        ));
    }
    if free_mode == Some(true) && !enabled.unwrap_or(cfg.enabled) {
        return Some(CtlError::new(
            "invalid_state",
            "free mode cannot be on while agent control is off",
        ));
    }
    None
}

#[cfg(test)]
#[path = "authorize_tests.rs"]
mod tests;
