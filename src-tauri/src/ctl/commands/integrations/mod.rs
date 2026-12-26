use std::sync::LazyLock;

use serde_json::Value;

use crate::ctl::CtlError;
use crate::ctl::precheck::PrecheckOutcome;
use crate::ctl::registry::CommandSpec;
use crate::mcp::{CallerInfo, DaemonContext};

mod agents;
pub mod app_ports;
mod browser;
mod crosssession;
mod hooks;
mod linear_common;
mod linear_gated;
mod linear_keys;
mod linear_prompts;
mod linear_reads;
mod linear_vault;
mod linear_writes;
mod obsidian;
pub mod ports;
pub(crate) mod restart;
mod rows;
mod scratchpad;
mod session_info;
mod summary;
mod updates;
mod vault;

const TEXT_CAP: usize = 20_000;

static ALL_ROWS: LazyLock<Vec<CommandSpec>> = LazyLock::new(|| rows::ROWS.to_vec());

pub fn rows() -> &'static [CommandSpec] {
    ALL_ROWS.as_slice()
}

pub async fn dispatch(
    name: &str,
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
    pin: Option<&Value>,
    confirmed: bool,
) -> Option<Result<Value, CtlError>> {
    if let Some(done) = session_info::run(name, ctx, caller, args).await {
        return Some(done);
    }
    if let Some(done) = agents::run(name, ctx, caller, args).await {
        return Some(done);
    }
    if let Some(done) = hooks::run(name, ctx, caller, args).await {
        return Some(done);
    }
    if let Some(done) = updates::run(name, ctx, caller, args, pin).await {
        return Some(done);
    }
    if let Some(done) = scratchpad::run(name, ctx, caller, args).await {
        return Some(done);
    }
    if let Some(done) = summary::run(name, ctx, caller, args).await {
        return Some(done);
    }
    if let Some(done) = obsidian::run(name, ctx, caller, args).await {
        return Some(done);
    }
    if let Some(done) = crosssession::run(name, ctx, caller, args).await {
        return Some(done);
    }
    if let Some(done) = linear_keys::run(name, ctx, args).await {
        return Some(done);
    }
    if let Some(done) = linear_reads::run(name, ctx, args).await {
        return Some(done);
    }
    if let Some(done) = linear_writes::run(name, ctx, args).await {
        return Some(done);
    }
    if let Some(done) = linear_gated::run(name, ctx, caller, args, pin).await {
        return Some(done);
    }
    if let Some(done) = linear_prompts::run(name, ctx, caller, args, confirmed, pin).await {
        return Some(done);
    }
    if let Some(done) = linear_vault::run(name, ctx, args).await {
        return Some(done);
    }
    browser::run(name, ctx, caller, args, pin).await
}

pub async fn precheck(
    name: &str,
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
) -> Result<PrecheckOutcome, CtlError> {
    match name {
        "updater.download" => updates::precheck_download(ctx, args),
        "app.restart" => Ok(updates::precheck_restart(ctx)),
        "browser.kill-port" => browser::precheck_kill(ctx, caller, args).await,
        "settings.set" => precheck_setting(args),
        "scratchpad.write" => scratchpad::precheck_write(ctx, args).await,
        "crosssession.clear" => crosssession::precheck_clear(args),
        "summary.set" => summary::precheck_set(args),
        "summary.set-project-disabled" => summary::precheck_project_disabled(args),
        "linear.comment" => linear_gated::precheck_comment(ctx, args).await,
        "linear.close-out" => linear_gated::precheck_close_out(ctx, caller, args).await,
        "linear.add-workspace" => Ok(linear_keys::precheck_add_workspace()),
        "linear.vault-write" => linear_vault::precheck_write(ctx, args).await,
        "linear.send-issue" => linear_prompts::precheck_send(ctx, caller, args).await,
        "linear.spawn-worktree" => linear_prompts::precheck_spawn(ctx, caller, args).await,
        "obsidian.config-set" => match obsidian::precheck(name, ctx, args).await {
            Some(done) => done,
            None => Ok(PrecheckOutcome::default()),
        },
        _ => Ok(PrecheckOutcome::default()),
    }
}

pub(crate) fn check_scratchpad_path(value: &str) -> Result<std::path::PathBuf, CtlError> {
    scratchpad::check_scratchpad_root(
        &crate::ctl::confine::ConfinementDirs::from_process(),
        std::path::Path::new(value),
    )
}

fn precheck_setting(args: &Value) -> Result<PrecheckOutcome, CtlError> {
    let (setting, value) = super::settings::validate(args)?;
    let mut outcome = PrecheckOutcome::default();
    if setting.path == "scratchpad_path"
        && let Some(path) = value.as_str()
    {
        let canonical = check_scratchpad_path(path)?;
        outcome.details.push(super::common::detail(
            "Folder",
            &canonical.to_string_lossy(),
        ));
    }
    Ok(outcome)
}

const CAPPED_TEXT: [(&str, &str); 4] = [
    ("linear.comment", "text"),
    ("linear.close-out", "comment"),
    ("linear.vault-write", "body"),
    ("scratchpad.write", "content"),
];

pub fn check_args(command: &str, args: &Value) -> Result<(), CtlError> {
    if command == "agent.override-set" {
        super::absolute_path(command, args, "project_path")?;
    }
    for (name, field) in CAPPED_TEXT {
        if name != command {
            continue;
        }
        let Some(text) = args.get(field).and_then(Value::as_str) else {
            continue;
        };
        if text.chars().count() > TEXT_CAP {
            return Err(CtlError::new(
                "invalid_args",
                format!("`{field}` is longer than {TEXT_CAP} characters"),
            )
            .with_hint("shorten it, or split it across several calls"));
        }
        if command == "linear.comment" && text.trim().is_empty() {
            return Err(CtlError::new("invalid_args", "`text` must not be blank"));
        }
    }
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
mod app_restart_tests;

#[cfg(test)]
mod browser_tests;

#[cfg(test)]
mod skill_text_tests;

#[cfg(test)]
mod ports_wiring_tests;

#[cfg(test)]
mod scratchpad_tests;

#[cfg(test)]
mod summary_tests;

#[cfg(test)]
mod vault_tests;

#[cfg(test)]
mod obsidian_tests;

#[cfg(test)]
mod obsidian_retired_tests;

#[cfg(test)]
mod crosssession_tests;

#[cfg(test)]
mod archived_tests;

#[cfg(test)]
mod review_round1_tests;

#[cfg(test)]
mod review_round2_tests;

#[cfg(test)]
mod linear_support;

#[cfg(test)]
mod linear_keys_tests;

#[cfg(test)]
mod linear_writes_tests;

#[cfg(test)]
mod linear_gated_tests;

#[cfg(test)]
mod linear_prompts_tests;

#[cfg(test)]
mod linear_vault_tests;

#[cfg(test)]
mod review_round4_tests;

#[cfg(test)]
mod review_round5_tests;

#[cfg(test)]
mod scratchpad_path_sec6_tests;

#[cfg(test)]
mod linear_send_sec6_tests;

#[cfg(test)]
mod scratchpad_default_ver7_tests;
