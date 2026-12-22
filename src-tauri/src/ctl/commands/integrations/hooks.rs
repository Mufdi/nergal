use serde_json::{Value, json};

use crate::agents::codex::setup as codex;
use crate::ctl::commands::git_files::util::{Out, read};
use crate::mcp::{CallerInfo, DaemonContext};
use crate::setup;

pub(super) async fn run(
    name: &str,
    ctx: &DaemonContext,
    _caller: &CallerInfo,
    _args: &Value,
) -> Option<Out> {
    Some(match name {
        "hooks.status" => status(ctx).await,
        "hooks.setup" => setup_claude(ctx).await,
        "hooks.setup-codex" => setup_codex(ctx).await,
        _ => return None,
    })
}

fn claude_status(path: &std::path::Path) -> Result<Value, String> {
    let status = setup::hooks_status_at(path).map_err(|e| format!("{e:#}"))?;
    serde_json::to_value(status).map_err(|e| e.to_string())
}

fn codex_status(path: &std::path::Path) -> Result<Value, String> {
    let status =
        codex::codex_hooks_status_at(path, which::which("codex").is_ok(), setup::binary_on_path());
    serde_json::to_value(status).map_err(|e| e.to_string())
}

async fn status(ctx: &DaemonContext) -> Out {
    let (claude, codex) = (
        ctx.ctl.ports.paths.claude_settings(),
        ctx.ctl.ports.paths.codex_hooks(),
    );
    read(ctx, None, move || {
        Ok(json!({"claude": claude_status(&claude)?, "codex": codex_status(&codex)?}))
    })
    .await
}

async fn setup_claude(ctx: &DaemonContext) -> Out {
    let path = ctx.ctl.ports.paths.claude_settings();
    read(ctx, None, move || {
        setup::run_at(&path).map_err(|e| format!("{e:#}"))?;
        claude_status(&path)
    })
    .await
}

async fn setup_codex(ctx: &DaemonContext) -> Out {
    let path = ctx.ctl.ports.paths.codex_hooks();
    let app = ctx.ctl.ports.app.clone();
    read(ctx, None, move || {
        codex::install_then(&path, move || app.refresh_codex_trust())
            .map_err(|e| format!("{e:#}"))?;
        codex_status(&path)
    })
    .await
}
