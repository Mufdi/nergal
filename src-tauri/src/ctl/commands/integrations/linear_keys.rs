use serde::Serialize;
use serde_json::{Value, json};

use super::linear_common::{WorkspaceDto, announce, api_failure};
use crate::ctl::CtlError;
use crate::ctl::commands::common::detail;
use crate::ctl::commands::git_files::util::{Out, db_effect, db_read, effect, json_of, need, read};
use crate::ctl::precheck::PrecheckOutcome;
use crate::linear::{self, auth, mirror};
use crate::mcp::DaemonContext;

const FALLBACK_WARNING: &str = "The system keyring is unavailable, so the Linear key is kept in a file in the Nergal config folder. Anyone who can read your files can read it.";

pub(super) async fn run(name: &str, ctx: &DaemonContext, args: &Value) -> Option<Out> {
    Some(match name {
        "linear.status" => status(ctx).await,
        "linear.validate-key" => validate_key(ctx).await,
        "linear.workspaces" => workspaces(ctx).await,
        "linear.sync" => sync(ctx).await,
        "linear.select-teams" => select_teams(ctx, args).await,
        "linear.set-active-workspace" => set_active_workspace(ctx, args).await,
        "linear.add-workspace" => add_workspace(ctx, args).await,
        "linear.remove-workspace" => remove_workspace(ctx, args).await,
        _ => return None,
    })
}

#[derive(Serialize)]
struct StatusDto {
    state: String,
    error: Option<String>,
    last_sync: Option<i64>,
    baseline_done: bool,
    viewer_id: Option<String>,
    viewer_name: Option<String>,
    selected_team_ids: Vec<String>,
    active_workspace_id: Option<String>,
    key_on_disk: bool,
    warning: Option<&'static str>,
}

async fn active_org(ctx: &DaemonContext) -> Result<Option<String>, CtlError> {
    db_read(ctx, |db| mirror::get_active_org(db.conn())).await
}

async fn on_disk(ctx: &DaemonContext, org: &str) -> Result<bool, CtlError> {
    let secrets = ctx.ctl.ports.secrets.clone();
    let account = auth::account_for(org);
    read(ctx, None, move || {
        Ok(secrets.is_plaintext_fallback(&account))
    })
    .await
}

async fn status(ctx: &DaemonContext) -> Out {
    let live = ctx.ctl.ports.linear.sync_status();
    let (active, mirrored) = db_read(ctx, |db| {
        Ok((
            mirror::get_active_org(db.conn())?,
            mirror::get_sync_state(db.conn())?,
        ))
    })
    .await?;
    let key_on_disk = match active.as_deref() {
        Some(org) => on_disk(ctx, org).await?,
        None => false,
    };
    json_of(&StatusDto {
        state: live.state,
        error: live.error,
        last_sync: mirrored.last_full_sync,
        baseline_done: mirrored.baseline_done,
        viewer_id: mirrored.viewer_id,
        viewer_name: live.viewer_name,
        selected_team_ids: mirrored.selected_team_ids,
        active_workspace_id: active,
        key_on_disk,
        warning: key_on_disk.then_some(FALLBACK_WARNING),
    })
}

async fn validate_key(ctx: &DaemonContext) -> Out {
    let no_key = || {
        CtlError::new(
            "no_linear_key",
            "no Linear key is stored for the active workspace",
        )
        .with_hint("add a workspace with `linear.add-workspace`")
    };
    let org = active_org(ctx).await?.ok_or_else(no_key)?;
    let secrets = ctx.ctl.ports.secrets.clone();
    let account = auth::account_for(&org);
    let stored = read(ctx, None, move || secrets.get(&account)).await?;
    if stored.is_none() {
        return Err(no_key());
    }
    let viewer = ctx.ctl.ports.linear.viewer().await.map_err(api_failure)?;
    Ok(json!({"id": viewer.id, "name": viewer.name}))
}

async fn workspaces(ctx: &DaemonContext) -> Out {
    let rows = db_read(ctx, |db| mirror::list_workspaces(db.conn())).await?;
    let listed: Vec<WorkspaceDto> = rows.into_iter().map(WorkspaceDto::from).collect();
    Ok(json!({"workspaces": json_of(&listed)?}))
}

async fn sync(ctx: &DaemonContext) -> Out {
    let linear_port = &ctx.ctl.ports.linear;
    let Some(next) = linear::status_after_sync_now(linear_port.sync_status()) else {
        return Ok(json!({"started": false, "state": "no_key"}));
    };
    linear_port.publish_sync_status(next);
    linear_port.restart_sync();
    announce(ctx, None);
    Ok(json!({"started": true, "state": "syncing"}))
}

async fn select_teams(ctx: &DaemonContext, args: &Value) -> Out {
    let teams: Vec<String> = args
        .get("team_ids")
        .and_then(Value::as_array)
        .ok_or_else(|| CtlError::new("invalid_args", "`team_ids` is required"))?
        .iter()
        .map(|id| {
            id.as_str()
                .map(str::to_string)
                .ok_or_else(|| CtlError::new("invalid_args", "`team_ids` holds team ids"))
        })
        .collect::<Result<_, _>>()?;
    let known = db_read(ctx, |db| mirror::read_teams(db.conn())).await?;
    if let Some(unknown) = teams
        .iter()
        .find(|id| !known.iter().any(|team| team.id == **id))
    {
        return Err(
            CtlError::new("invalid_args", format!("no team `{unknown}` in the mirror"))
                .with_hint("run `linear.teams` to see the ids"),
        );
    }
    let mut seen = std::collections::HashSet::new();
    let teams: Vec<String> = teams
        .into_iter()
        .filter(|id| seen.insert(id.clone()))
        .collect();
    let stored = teams.clone();
    db_effect(ctx, move |db| {
        mirror::set_selected_teams(db.conn(), &stored)
    })
    .await?;
    let linear_port = &ctx.ctl.ports.linear;
    linear_port.publish_sync_status(linear::status_after_teams_selected(
        linear_port.sync_status(),
        &teams,
    ));
    linear_port.restart_sync();
    announce(ctx, None);
    Ok(json!({"selected_team_ids": teams}))
}

fn valid_org(org: &str) -> Result<(), CtlError> {
    auth::validate_org_id(org)
        .map_err(|_| CtlError::new("invalid_args", "`org_id` is not a workspace id"))
}

async fn set_active_workspace(ctx: &DaemonContext, args: &Value) -> Out {
    let org = need(args, "org_id")?.to_string();
    valid_org(&org)?;
    let target = org.clone();
    let switched = db_effect(ctx, move |db| {
        Ok(linear::activate_workspace(db.conn(), &target))
    })
    .await?;
    switched.map_err(|message| {
        CtlError::new("unknown_workspace", message)
            .with_hint("run `linear.workspaces` to see the ids")
    })?;
    let linear_port = &ctx.ctl.ports.linear;
    linear_port.publish_sync_status(linear::status_after_key_set(linear_port.sync_status()));
    linear_port.restart_sync();
    announce(ctx, None);
    Ok(json!({"org_id": org, "active": true}))
}

/// Linear names the organization only after the key is sent, so the dialog cannot show it.
pub(super) fn precheck_add_workspace() -> PrecheckOutcome {
    PrecheckOutcome {
        details: vec![detail(
            "Workspace",
            "Not known yet: Linear names the organization only after you click Allow and the key is checked",
        )],
        ..PrecheckOutcome::default()
    }
}

async fn add_workspace(ctx: &DaemonContext, args: &Value) -> Out {
    let key = need(args, "api_key")?.trim().to_string();
    if key.is_empty() {
        return Err(CtlError::new("invalid_args", "`api_key` must not be blank"));
    }
    let org = ctx
        .ctl
        .ports
        .linear
        .resolve_organization(&key)
        .await
        .map_err(|message| {
            CtlError::new("failed", message).with_hint("check that the key is a valid Linear key")
        })?;
    valid_org(&org.id)?;

    let secrets = ctx.ctl.ports.secrets.clone();
    let account = auth::account_for(&org.id);
    let stored_as = account.clone();
    effect(None, move || secrets.set(&stored_as, &key)).await?;

    let (id, name, url_key) = (org.id.clone(), org.name.clone(), org.url_key.clone());
    let active = db_effect(ctx, move |db| {
        linear::record_workspace(db.conn(), &id, &name, url_key.as_deref())
    })
    .await?;
    let linear_port = &ctx.ctl.ports.linear;
    if active {
        linear_port.publish_sync_status(linear::status_after_key_set(linear_port.sync_status()));
        linear_port.restart_sync();
    }
    let key_on_disk = on_disk(ctx, &org.id).await?;
    announce(ctx, None);
    Ok(json!({
        "org_id": org.id,
        "name": org.name,
        "url_key": org.url_key,
        "active": active,
        "key_on_disk": key_on_disk,
        "warning": key_on_disk.then_some(FALLBACK_WARNING),
    }))
}

async fn remove_workspace(ctx: &DaemonContext, args: &Value) -> Out {
    let org = need(args, "org_id")?.to_string();
    valid_org(&org)?;
    let target = org.clone();
    let known = db_read(ctx, move |db| mirror::workspace_exists(db.conn(), &target)).await?;
    if !known {
        return Err(
            CtlError::new("unknown_workspace", format!("no Linear workspace `{org}`"))
                .with_hint("run `linear.workspaces` to see the ids"),
        );
    }
    let secrets = ctx.ctl.ports.secrets.clone();
    let account = auth::account_for(&org);
    effect(None, move || secrets.delete(&account)).await?;
    let target = org.clone();
    let was_active = db_effect(ctx, move |db| linear::forget_workspace(db.conn(), &target)).await?;
    if was_active {
        let linear_port = &ctx.ctl.ports.linear;
        linear_port.publish_sync_status(linear::status_after_key_cleared());
        linear_port.restart_sync();
    }
    announce(ctx, None);
    Ok(json!({"org_id": org, "was_active": was_active}))
}
