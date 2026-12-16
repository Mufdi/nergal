use std::path::Path;

use serde_json::{Value, json};

use crate::agents::AgentId;
use crate::commands::workspaces_sessions::list_available_agents_core;
use crate::config::Config;
use crate::ctl::CtlError;
use crate::ctl::commands::common::failed;
use crate::ctl::commands::git_files::util::{Out, json_of, need};
use crate::mcp::{CallerInfo, DaemonContext};

pub(super) async fn run(
    name: &str,
    ctx: &DaemonContext,
    _caller: &CallerInfo,
    args: &Value,
) -> Option<Out> {
    Some(match name {
        "agent.list" => list(ctx).await,
        "agent.rescan" => rescan(ctx).await,
        "agent.resolve" => resolve(ctx, args),
        "agent.overrides" => Ok(overrides(ctx)),
        "agent.override-set" => override_set(ctx, args),
        _ => return None,
    })
}

async fn list(ctx: &DaemonContext) -> Out {
    let agents = list_available_agents_core(&ctx.agents).await;
    Ok(json!({"agents": json_of(&agents)?}))
}

async fn rescan(ctx: &DaemonContext) -> Out {
    ctx.ctl.ports.app.rescan_agents().await;
    Ok(json!({"rescanned": true}))
}

fn resolve(ctx: &DaemonContext, args: &Value) -> Out {
    let project = need(args, "project_path")?;
    let agent = ctx
        .ctl
        .config
        .load_read_only()
        .resolve_agent_for_project(Path::new(project))
        .unwrap_or_else(|| AgentId::claude_code().as_str().to_string());
    Ok(json!({"project_path": project, "agent": agent}))
}

fn overrides(ctx: &DaemonContext) -> Value {
    json!({"overrides": ctx.ctl.config.load_read_only().agent_overrides})
}

fn override_set(ctx: &DaemonContext, args: &Value) -> Out {
    let project = need(args, "project_path")?;
    let agent = match args.get("agent") {
        None | Some(Value::Null) => None,
        Some(Value::String(id)) => Some(registered(ctx, id)?),
        Some(_) => {
            return Err(CtlError::new(
                "invalid_args",
                "`agent` must be an agent id or null",
            ));
        }
    };
    let key = Config::canonicalize_project_path(Path::new(project));
    let stored = key.clone();
    let chosen = agent.clone();
    ctx.ctl
        .config
        .update(move |config| {
            match chosen {
                Some(id) => config.agent_overrides.insert(stored, id),
                None => config.agent_overrides.remove(&stored),
            };
            Ok(())
        })
        .map_err(failed)?;
    Ok(json!({"project_path": key, "agent": agent}))
}

fn registered(ctx: &DaemonContext, id: &str) -> Result<String, CtlError> {
    let known = AgentId::new(id)
        .ok()
        .is_some_and(|agent| ctx.agents.registry.get(&agent).is_some());
    if known {
        return Ok(id.to_string());
    }
    Err(
        CtlError::new("unknown_agent", format!("no agent is registered as `{id}`"))
            .with_hint("run `agent.list` to see the ids"),
    )
}
