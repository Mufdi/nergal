use serde_json::{Value, json};

use crate::config::SummaryBackend;
use crate::ctl::CtlError;
use crate::ctl::commands::common::failed;
use crate::ctl::commands::git_files::util::{Out, arg_str, effect, json_of, need, read};
use crate::ctl::precheck::PrecheckOutcome;
use crate::mcp::summary::{
    SummaryPatch, SummarySettings, summary_set_core, summary_set_project_disabled_core,
};
use crate::mcp::{CallerInfo, DaemonContext};

const KEY_NAME: &str = "summary-api-key";

pub(super) async fn run(
    name: &str,
    ctx: &DaemonContext,
    _caller: &CallerInfo,
    args: &Value,
) -> Option<Out> {
    Some(match name {
        "summary.get" => get(ctx).await,
        "summary.set" => set(ctx, args).await,
        "summary.set-project-disabled" => set_project_disabled(ctx, args).await,
        "summary.set-api-key" => set_api_key(ctx, args).await,
        "summary.clear-api-key" => clear_api_key(ctx).await,
        _ => return None,
    })
}

async fn get(ctx: &DaemonContext) -> Out {
    let secrets = ctx.ctl.ports.secrets.clone();
    let has_key = read(ctx, None, move || {
        Ok(secrets
            .get(KEY_NAME)
            .map(|key| key.is_some())
            .unwrap_or(false))
    })
    .await?;
    let settings = SummarySettings::from_config(ctx.ctl.config.load_read_only().summary, has_key);
    json_of(&settings)
}

fn optional_text(args: &Value, field: &str) -> Result<Option<Option<String>>, CtlError> {
    match args.get(field) {
        None => Ok(None),
        Some(Value::Null) => Ok(Some(None)),
        Some(Value::String(text)) => {
            let trimmed = text.trim();
            Ok(Some((!trimmed.is_empty()).then(|| trimmed.to_string())))
        }
        Some(_) => Err(CtlError::new(
            "invalid_args",
            format!("`{field}` must be text or null"),
        )),
    }
}

fn parse_backend(args: &Value) -> Result<Option<SummaryBackend>, CtlError> {
    match arg_str(args, "backend") {
        None => Ok(None),
        Some("off") => Ok(Some(SummaryBackend::Off)),
        Some("agent_cli") => Ok(Some(SummaryBackend::AgentCli)),
        Some("api_key") => Ok(Some(SummaryBackend::ApiKey)),
        Some(other) => Err(CtlError::new(
            "invalid_args",
            format!("`backend` must be off, agent_cli or api_key, got `{other}`"),
        )),
    }
}

fn patch_of(args: &Value) -> Result<SummaryPatch, CtlError> {
    Ok(SummaryPatch {
        backend: parse_backend(args)?,
        agent_command: optional_text(args, "agent_command")?,
        api_base_url: optional_text(args, "api_base_url")?,
        api_model: optional_text(args, "api_model")?,
        translation_language: None,
    })
}

fn disabled_of(args: &Value) -> Result<bool, CtlError> {
    args.get("disabled")
        .and_then(Value::as_bool)
        .ok_or_else(|| CtlError::new("invalid_args", "`disabled` must be true or false"))
}

pub(super) fn precheck_set(args: &Value) -> Result<PrecheckOutcome, CtlError> {
    patch_of(args).map(|_| PrecheckOutcome::default())
}

pub(super) fn precheck_project_disabled(args: &Value) -> Result<PrecheckOutcome, CtlError> {
    need(args, "project_path")?;
    disabled_of(args).map(|_| PrecheckOutcome::default())
}

async fn set(ctx: &DaemonContext, args: &Value) -> Out {
    let patch = patch_of(args)?;
    summary_set_core(&ctx.ctl.config, patch).map_err(failed)?;
    get(ctx).await
}

async fn set_project_disabled(ctx: &DaemonContext, args: &Value) -> Out {
    let project = need(args, "project_path")?.to_string();
    let disabled = disabled_of(args)?;
    let key =
        summary_set_project_disabled_core(&ctx.ctl.config, &project, disabled).map_err(failed)?;
    Ok(json!({"project_path": key, "disabled": disabled}))
}

async fn set_api_key(ctx: &DaemonContext, args: &Value) -> Out {
    let key = need(args, "api_key")?.trim().to_string();
    if key.is_empty() {
        return Err(CtlError::new("invalid_args", "`api_key` must not be blank"));
    }
    let secrets = ctx.ctl.ports.secrets.clone();
    effect(None, move || secrets.set(KEY_NAME, &key)).await?;
    Ok(json!({"stored": true}))
}

async fn clear_api_key(ctx: &DaemonContext) -> Out {
    let secrets = ctx.ctl.ports.secrets.clone();
    effect(None, move || secrets.delete(KEY_NAME)).await?;
    Ok(json!({"cleared": true}))
}
