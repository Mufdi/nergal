use serde_json::Value;

use crate::ctl::CtlError;
use crate::ctl::precheck::PrecheckOutcome;
use crate::ctl::registry::CommandSpec;
use crate::mcp::{CallerInfo, DaemonContext};

pub mod ports;

pub fn rows() -> &'static [CommandSpec] {
    &[]
}

pub async fn dispatch(
    _name: &str,
    _ctx: &DaemonContext,
    _caller: &CallerInfo,
    _args: &Value,
    _pin: Option<&Value>,
    _confirmed: bool,
) -> Option<Result<Value, CtlError>> {
    None
}

pub async fn precheck(
    _name: &str,
    _ctx: &DaemonContext,
    _caller: &CallerInfo,
    _args: &Value,
) -> Result<PrecheckOutcome, CtlError> {
    Ok(PrecheckOutcome::default())
}

pub fn check_args(_command: &str, _args: &Value) -> Result<(), CtlError> {
    Ok(())
}

#[cfg(test)]
pub(crate) mod ports_fakes;

#[cfg(test)]
pub(crate) mod support;

#[cfg(test)]
mod mod_tests;

#[cfg(test)]
mod multiline_tests;

#[cfg(test)]
mod dto_tests;

#[cfg(test)]
mod domain_refresh_tests;

#[cfg(test)]
mod reads_tests;

#[cfg(test)]
mod session_info_tests;

#[cfg(test)]
mod agents_tests;

#[cfg(test)]
mod hooks_tests;

#[cfg(test)]
mod updater_tests;

#[cfg(test)]
mod browser_tests;

#[cfg(test)]
mod skill_text_tests;
