use serde_json::{Value, json};

use super::linear_common::{announce, api_failure, issue_id_of, state_of, team_of};
use crate::ctl::CtlError;
use crate::ctl::commands::git_files::util::{Out, db_effect, db_read, need};
use crate::linear::{mirror, now_secs, write_cores};
use crate::mcp::DaemonContext;

pub(super) async fn run(name: &str, ctx: &DaemonContext, args: &Value) -> Option<Out> {
    Some(match name {
        "linear.set-state" => set_state(ctx, args).await,
        "linear.mark-duplicate" => mark_duplicate(ctx, args).await,
        "linear.set-assignee" => set_assignee(ctx, args).await,
        "linear.set-cycle" => set_cycle(ctx, args).await,
        "linear.mark-closed-out" => mark_closed_out(ctx, args, true).await,
        "linear.unmark-closed-out" => mark_closed_out(ctx, args, false).await,
        _ => return None,
    })
}

async fn set_state(ctx: &DaemonContext, args: &Value) -> Out {
    let issue_id = issue_id_of(ctx, args, "issue").await?;
    let state_id = state_of(ctx, &issue_id, need(args, "state")?).await?;
    let ports = &ctx.ctl.ports.linear;
    write_cores::set_state(&ctx.db, &**ports, &ports.writeback(), &issue_id, &state_id)
        .await
        .map_err(api_failure)?;
    announce(ctx, None);
    Ok(json!({"issue_id": issue_id, "state_id": state_id}))
}

async fn mark_duplicate(ctx: &DaemonContext, args: &Value) -> Out {
    let issue_id = issue_id_of(ctx, args, "issue").await?;
    let canonical_id = issue_id_of(ctx, args, "canonical").await?;
    if canonical_id == issue_id {
        return Err(CtlError::new(
            "invalid_args",
            "an issue cannot be a duplicate of itself",
        ));
    }
    let state_id = state_of(ctx, &issue_id, need(args, "state")?).await?;
    let ports = &ctx.ctl.ports.linear;
    write_cores::mark_duplicate(
        &ctx.db,
        &**ports,
        &ports.writeback(),
        &issue_id,
        &canonical_id,
        &state_id,
    )
    .await
    .map_err(api_failure)?;
    announce(ctx, None);
    Ok(json!({"issue_id": issue_id, "canonical_id": canonical_id, "state_id": state_id}))
}

async fn viewer_id(ctx: &DaemonContext) -> Result<String, CtlError> {
    db_read(ctx, |db| Ok(mirror::get_sync_state(db.conn())?.viewer_id))
        .await?
        .ok_or_else(|| {
            CtlError::new("viewer_unknown", "the Linear user is not known yet")
                .with_hint("run `linear.sync`, then retry; `me` never falls back to unassigning")
        })
}

/// `null` clears the field; a missing key is a mistake, not a clear.
fn nullable_arg(args: &Value, key: &str) -> Result<Option<String>, CtlError> {
    match args.get(key) {
        Some(Value::Null) => Ok(None),
        Some(Value::String(value)) if !value.trim().is_empty() => Ok(Some(value.clone())),
        _ => Err(CtlError::new(
            "invalid_args",
            format!("`{key}` is required; pass null to clear it"),
        )),
    }
}

async fn set_assignee(ctx: &DaemonContext, args: &Value) -> Out {
    let issue_id = issue_id_of(ctx, args, "issue").await?;
    let assignee = match nullable_arg(args, "assignee")? {
        Some(who) if who == "me" => Some(viewer_id(ctx).await?),
        other => other,
    };
    let ports = &ctx.ctl.ports.linear;
    write_cores::set_assignee(
        &ctx.db,
        &**ports,
        &ports.writeback(),
        &issue_id,
        assignee.as_deref(),
    )
    .await
    .map_err(api_failure)?;
    announce(ctx, None);
    Ok(json!({"issue_id": issue_id, "assignee_id": assignee}))
}

async fn set_cycle(ctx: &DaemonContext, args: &Value) -> Out {
    let issue_id = issue_id_of(ctx, args, "issue").await?;
    let cycle = nullable_arg(args, "cycle")?;
    if let Some(wanted) = cycle.as_deref() {
        let team = team_of(ctx, &issue_id).await?;
        let cycles = db_read(ctx, move |db| mirror::read_team_cycles(db.conn(), &team)).await?;
        if !cycles.iter().any(|known| known.id == wanted) {
            return Err(CtlError::new(
                "unknown_cycle",
                format!("the team has no cycle `{wanted}`"),
            )
            .with_hint("run `linear.cycles` to see the ids"));
        }
    }
    let ports = &ctx.ctl.ports.linear;
    write_cores::set_cycle(
        &ctx.db,
        &**ports,
        &ports.writeback(),
        &issue_id,
        cycle.as_deref(),
    )
    .await
    .map_err(api_failure)?;
    announce(ctx, None);
    Ok(json!({"issue_id": issue_id, "cycle_id": cycle}))
}

async fn mark_closed_out(ctx: &DaemonContext, args: &Value, marked: bool) -> Out {
    let issue_id = issue_id_of(ctx, args, "issue").await?;
    let target = issue_id.clone();
    db_effect(ctx, move |db| {
        if marked {
            mirror::mark_closed_out(db.conn(), &target, now_secs())
        } else {
            mirror::unmark_closed_out(db.conn(), &target)
        }
    })
    .await?;
    announce(ctx, None);
    Ok(json!({"issue_id": issue_id, "closed_out": marked}))
}
