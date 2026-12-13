use serde_json::{Value, json};

use crate::config::AgentControlConfig;
use crate::ctl::CtlError;
use crate::mcp::{CallerInfo, DaemonContext};

/// The switches the user confirmed in a dialog; empty when no dialog was needed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AuthorizedOn {
    pub enabled: bool,
    pub free_mode: bool,
}

fn state_json(state: AgentControlConfig) -> Value {
    json!({ "enabled": state.enabled, "free_mode": state.free_mode })
}

pub fn status(ctx: &DaemonContext) -> Value {
    state_json(ctx.ctl.config.load_read_only().agent_control)
}

enum Stop {
    Refused(CtlError),
    Unchanged(AgentControlConfig),
}

struct Written {
    previous: AgentControlConfig,
    next: AgentControlConfig,
}

/// The write recomputes, against the freshly loaded state, which switches go
/// from off to on: the user may have changed them since the call was decided.
pub fn set(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
    authorized: AuthorizedOn,
) -> Result<Value, CtlError> {
    let want_enabled = args.get("enabled").and_then(Value::as_bool);
    let want_free = args.get("free_mode").and_then(Value::as_bool);
    let mut stop = None;
    let written = ctx.ctl.config.update(|config| {
        let current = config.agent_control;
        let next = current.after_set(want_enabled, want_free);
        let turns_on_enabled = next.enabled && !current.enabled;
        let turns_on_free = next.free_mode && !current.effective_free_mode();
        if (turns_on_enabled && !authorized.enabled) || (turns_on_free && !authorized.free_mode) {
            stop = Some(Stop::Refused(CtlError::new(
                "invalid_state",
                "the switch state changed since the call was approved",
            )));
            return Err(String::new());
        }
        if want_free == Some(true) && !next.enabled {
            stop = Some(Stop::Refused(CtlError::new(
                "invalid_state",
                "free mode cannot be on while agent control is off",
            )));
            return Err(String::new());
        }
        if next == current {
            stop = Some(Stop::Unchanged(current));
            return Err(String::new());
        }
        config.agent_control = next;
        Ok(Written {
            previous: current,
            next,
        })
    });
    match (written, stop) {
        (Ok(Written { previous, next }), _) => {
            ctx.ctl.host.emit(
                "ctl:switch-changed",
                json!({
                    "caller_label": caller.label,
                    "enabled": next.enabled,
                    "free_mode": next.free_mode,
                    "was_enabled": previous.enabled,
                    "was_free_mode": previous.free_mode,
                }),
            );
            let mut state = state_json(next);
            if let Some(targets) = &ctx.ctl.skill_targets
                && next.enabled != previous.enabled
            {
                state["skill"] = crate::agent_skill::sync_both(targets, next.enabled).to_json();
            }
            Ok(state)
        }
        (Err(_), Some(Stop::Unchanged(current))) => Ok(state_json(current)),
        (Err(_), Some(Stop::Refused(refusal))) => Err(refusal),
        (Err(message), None) => Err(CtlError::new("failed", message)),
    }
}

pub fn activity_list(ctx: &DaemonContext, args: &Value) -> Result<Value, CtlError> {
    let limit = args.get("limit").and_then(Value::as_u64).unwrap_or(50) as usize;
    let before_id = args.get("before_id").and_then(Value::as_i64);
    let entries = ctx
        .with_db(|db| db.list_agent_activity_rows(limit, before_id))
        .map_err(|e| CtlError::new("failed", format!("{e:#}")))?;
    Ok(json!(entries))
}

#[cfg(test)]
#[path = "agent_control_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "agent_control_legacy_tests.rs"]
mod legacy_tests;

#[cfg(test)]
#[path = "agent_control_free_tests.rs"]
mod free_tests;
