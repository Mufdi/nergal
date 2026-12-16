use std::sync::Arc;

use serde_json::{Value, json};

use super::ports::{ContainerInfo, PortOwnerInfo, ProcessPort};
use crate::ctl::CtlError;
use crate::ctl::commands::common::detail;
use crate::ctl::commands::git_files::util::{Out, effect, need, read};
use crate::ctl::precheck::PrecheckOutcome;
use crate::mcp::{CallerInfo, DaemonContext};

const ANCESTOR_DEPTH: usize = 64;

pub(super) async fn run(
    name: &str,
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
    pin: Option<&Value>,
) -> Option<Out> {
    Some(match name {
        "browser.validate-url" => validate_url(args),
        "browser.ports" => ports(ctx).await,
        "browser.port-info" => port_info(ctx, args).await,
        "browser.kill-port" => kill_port(ctx, caller, args, pin).await,
        _ => return None,
    })
}

fn port_arg(args: &Value) -> Result<u16, CtlError> {
    args.get("port")
        .and_then(Value::as_u64)
        .and_then(|port| u16::try_from(port).ok())
        .filter(|port| *port > 0)
        .ok_or_else(|| CtlError::new("invalid_args", "`port` must be between 1 and 65535"))
}

fn validate_url(args: &Value) -> Out {
    let raw = need(args, "url")?;
    let parsed = crate::browser::validate_url(raw)
        .map_err(|message| CtlError::new("invalid_url", message))?;
    Ok(json!({"url": parsed.to_string()}))
}

fn not_found(port: u16) -> CtlError {
    CtlError::new("port_not_found", format!("nothing listens on port {port}"))
        .with_hint("run `browser.ports` to see the listening ports")
}

fn protected(port: u16, why: &str) -> CtlError {
    CtlError::new(
        "port_protected",
        format!("port {port} is {why} and cannot be stopped from here"),
    )
}

async fn ports(ctx: &DaemonContext) -> Out {
    let process = ctx.ctl.ports.process.clone();
    let listening = read(ctx, None, move || Ok(process.listening_ports())).await?;
    let hidden = ctx.ctl.ports.app.app_port();
    let shown: Vec<u16> = listening
        .into_iter()
        .filter(|port| Some(*port) != hidden)
        .collect();
    Ok(json!({"ports": shown}))
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Owner {
    Process(PortOwnerInfo),
    Container(ContainerInfo),
}

fn resolve_owner(process: &dyn ProcessPort, port: u16) -> Option<Owner> {
    process
        .port_owner(port)
        .map(Owner::Process)
        .or_else(|| process.docker_container(port).map(Owner::Container))
}

async fn owner_of(ctx: &DaemonContext, port: u16) -> Result<Option<Owner>, CtlError> {
    let process = ctx.ctl.ports.process.clone();
    read(ctx, None, move || Ok(resolve_owner(&*process, port))).await
}

async fn port_info(ctx: &DaemonContext, args: &Value) -> Out {
    let port = port_arg(args)?;
    if ctx.ctl.ports.app.app_port() == Some(port) {
        return Err(not_found(port));
    }
    match owner_of(ctx, port).await?.ok_or_else(|| not_found(port))? {
        Owner::Process(owner) => Ok(json!({
            "port": port,
            "kind": "process",
            "label": owner.label,
            "project": owner.project,
            "pid": owner.pid,
        })),
        Owner::Container(container) => Ok(json!({
            "port": port,
            "kind": "docker",
            "label": container.name,
            "project": container.image,
            "pid": null,
        })),
    }
}

fn protected_reason(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    owner: &Owner,
) -> Option<&'static str> {
    let Owner::Process(process) = owner else {
        return None;
    };
    if process.pid == ctx.ctl.ports.process.own_pid() {
        return Some("Nergal's own listener");
    }
    let from_caller = caller.peer_pid.is_some_and(|peer| {
        peer == process.pid
            || ctx
                .ctl
                .proc_info
                .ancestors(peer, ANCESTOR_DEPTH)
                .contains(&process.pid)
    });
    from_caller.then_some("part of the caller's own process tree")
}

fn pin_of(port: u16, owner: &Owner) -> Value {
    match owner {
        Owner::Process(process) => json!({
            "port": port,
            "kind": "process",
            "pid": process.pid,
            "start_time": process.start_time,
        }),
        Owner::Container(container) => json!({
            "port": port,
            "kind": "container",
            "name": container.name,
        }),
    }
}

pub(super) async fn precheck_kill(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
) -> Result<PrecheckOutcome, CtlError> {
    let port = port_arg(args)?;
    if ctx.ctl.ports.app.app_port() == Some(port) {
        return Err(protected(port, "the port that serves the Nergal window"));
    }
    let owner = owner_of(ctx, port).await?.ok_or_else(|| not_found(port))?;
    if let Some(why) = protected_reason(ctx, caller, &owner) {
        return Err(protected(port, why));
    }
    let mut details = match &owner {
        Owner::Process(process) => vec![
            detail("Process", &process.label),
            detail("Project", process.project.as_deref().unwrap_or("unknown")),
            detail("PID", &process.pid.to_string()),
        ],
        Owner::Container(container) => vec![
            detail("Container", &container.name),
            detail("Image", &container.image),
        ],
    };
    details.push(detail("Port", &port.to_string()));
    Ok(PrecheckOutcome {
        details,
        pin: Some(pin_of(port, &owner)),
        ..PrecheckOutcome::default()
    })
}

fn changed() -> CtlError {
    CtlError::new(
        "target_changed",
        "the port has another owner than the one the dialog showed; nothing was stopped",
    )
}

async fn kill_port(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
    pin: Option<&Value>,
) -> Out {
    let port = port_arg(args)?;
    let pin =
        pin.ok_or_else(|| CtlError::new("internal", "kill-port ran without a pinned owner"))?;
    let owner = owner_of(ctx, port).await?.ok_or_else(changed)?;
    if *pin != pin_of(port, &owner) || protected_reason(ctx, caller, &owner).is_some() {
        return Err(changed());
    }
    let process: Arc<dyn ProcessPort> = ctx.ctl.ports.process.clone();
    match owner {
        Owner::Process(owner) => {
            let pid = owner.pid;
            effect(None, move || process.kill_pid(pid)).await?;
            Ok(json!({"port": port, "stopped": "process", "pid": pid}))
        }
        Owner::Container(container) => {
            let name = container.name.clone();
            effect(None, move || process.docker_stop(&name)).await?;
            Ok(json!({"port": port, "stopped": "container", "container": container.name}))
        }
    }
}
