use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::{Value, json};

use super::emit_domain;
use crate::ctl::CtlError;
use crate::ctl::commands::blocking::{Pool, run_effect, run_read};
use crate::ctl::commands::common::session_row_in;
use crate::ctl::commands::resolve::{ResolvedSession, resolve_session_in, session_id_of};
use crate::ctl::confine::{self, Mode};
use crate::mcp::{CallerInfo, DaemonContext};

pub(crate) type Out = Result<Value, CtlError>;

pub(crate) const OUTPUT_LIMIT: usize = 1024 * 1024;

pub(crate) fn invalid(message: impl Into<String>) -> CtlError {
    CtlError::new("invalid_args", message)
}

pub(crate) fn arg_str<'a>(args: &'a Value, key: &str) -> Option<&'a str> {
    args.get(key).and_then(Value::as_str)
}

pub(crate) fn need<'a>(args: &'a Value, key: &str) -> Result<&'a str, CtlError> {
    arg_str(args, key).ok_or_else(|| invalid(format!("`{key}` is required")))
}

pub(crate) fn arg_u64(args: &Value, key: &str) -> Option<u64> {
    args.get(key).and_then(Value::as_u64)
}

pub(crate) fn need_u32(args: &Value, key: &str) -> Result<u32, CtlError> {
    arg_u64(args, key)
        .and_then(|n| u32::try_from(n).ok())
        .ok_or_else(|| invalid(format!("`{key}` is required")))
}

pub(crate) fn json_of<T: Serialize>(value: &T) -> Out {
    serde_json::to_value(value).map_err(|e| CtlError::new("internal", e.to_string()))
}

pub(crate) fn with_session(mut value: Value, session_id: &str) -> Value {
    match value.as_object_mut() {
        Some(map) => {
            map.insert("session_id".into(), json!(session_id));
            value
        }
        None => json!({"session_id": session_id, "value": value}),
    }
}

pub(crate) fn db(ctx: &DaemonContext) -> crate::db::SharedDb {
    ctx.db.clone()
}

/// Resolves the target and refuses when it differs from what the dialog showed.
pub(crate) async fn session(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
    pin: Option<&Value>,
) -> Result<ResolvedSession, CtlError> {
    let resolved = resolve_pooled(ctx, caller, args).await?;
    if let Some(pin) = pin.filter(|pin| pin.get("cwd").is_some()) {
        let same = pin["session_id"] == json!(resolved.id)
            && pin["cwd"] == json!(resolved.cwd)
            && pin["worktree_branch"] == json!(resolved.worktree_branch);
        if !same {
            return Err(CtlError::new(
                "target_changed",
                "the session changed after the dialog was shown",
            ));
        }
    }
    Ok(resolved)
}

/// The session lookup reads the database and the worktree path, so it never runs on the
/// connection task.
pub(crate) async fn resolve_pooled(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
) -> Result<ResolvedSession, CtlError> {
    let (db, id) = (db(ctx), session_id_of(caller, args)?);
    read_ctl(ctx, None, move || resolve_session_in(&db, id)).await
}

pub(crate) async fn session_row_pooled(
    ctx: &DaemonContext,
    id: &str,
) -> Result<crate::models::Session, CtlError> {
    let (db, id) = (db(ctx), id.to_string());
    read_ctl(ctx, None, move || session_row_in(&db, &id)).await
}

fn locked<T>(
    db: &crate::db::SharedDb,
    work: impl FnOnce(&crate::db::Database) -> anyhow::Result<T>,
) -> Result<T, String> {
    let guard = db.lock().map_err(|_| "db lock poisoned".to_string())?;
    work(&guard).map_err(|e| format!("{e:#}"))
}

pub(crate) async fn db_read<T: Send + 'static>(
    ctx: &DaemonContext,
    work: impl FnOnce(&crate::db::Database) -> anyhow::Result<T> + Send + 'static,
) -> Result<T, CtlError> {
    let handle = db(ctx);
    read(ctx, None, move || locked(&handle, work)).await
}

pub(crate) async fn db_effect<T: Send + 'static>(
    ctx: &DaemonContext,
    work: impl FnOnce(&crate::db::Database) -> anyhow::Result<T> + Send + 'static,
) -> Result<T, CtlError> {
    let handle = db(ctx);
    effect(None, move || locked(&handle, work)).await
}

pub(crate) async fn read<T: Send + 'static>(
    ctx: &DaemonContext,
    cwd: Option<&Path>,
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, CtlError> {
    run_read(&ctx.ctl.pools, Pool::Local, cwd, work).await
}

pub(crate) async fn network<T: Send + 'static>(
    ctx: &DaemonContext,
    cwd: Option<&Path>,
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, CtlError> {
    run_read(&ctx.ctl.pools, Pool::Network, cwd, work).await
}

pub(crate) async fn effect<T: Send + 'static>(
    cwd: Option<&Path>,
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, CtlError> {
    run_effect(cwd, work).await
}

pub(crate) fn changed(ctx: &DaemonContext, domain: &str, session_id: &str) {
    emit_domain(&*ctx.ctl.host, domain, Some(session_id), None, None);
}

pub(crate) fn cut_output(text: &str) -> (String, bool) {
    let (cut, truncated) = crate::ctl::commands::blocking::cut_text(text, OUTPUT_LIMIT);
    let truncated = truncated || cut.len() >= OUTPUT_LIMIT;
    (cut, truncated)
}

/// Names the caller by kind so text it writes for a human or another agent cannot pass as the
/// user's own.
pub(crate) fn caller_kind(caller: &CallerInfo) -> String {
    let label = crate::ctl::redact::bounded_label(&caller.label);
    if caller.session.is_some() {
        format!("agent session {label}")
    } else if caller.is_unattributed() {
        "an unattributed caller".to_string()
    } else {
        let process = label.strip_prefix("external: ").unwrap_or(&label);
        format!("external terminal {process}")
    }
}

/// The session name is chosen by the agent itself, so the stored origin and the text sent to
/// another agent also carry the id the daemon assigned.
pub(crate) fn caller_origin(caller: &CallerInfo) -> String {
    match &caller.session {
        Some(id) => format!(
            "{} [session id {}]",
            caller_kind(caller),
            crate::ctl::redact::bounded_label(id)
        ),
        None => caller_kind(caller),
    }
}

pub(crate) fn confine_blocking(
    dirs: &confine::ConfinementDirs,
    root: &Path,
    rel: &str,
    mode: Mode,
) -> Result<PathBuf, CtlError> {
    let roots = confine::protected_roots_from(dirs);
    confine::resolve_confined_with(&roots, dirs, root, rel, mode, None)
}

/// Runs work that reports a `CtlError` of its own on the read pool, so a precheck that touches
/// the disk never blocks the connection task.
pub(crate) async fn read_ctl<T: Send + 'static>(
    ctx: &DaemonContext,
    cwd: Option<&Path>,
    work: impl FnOnce() -> Result<T, CtlError> + Send + 'static,
) -> Result<T, CtlError> {
    read(ctx, cwd, move || Ok(work())).await?
}

pub(crate) async fn confine_path(
    ctx: &DaemonContext,
    root: &Path,
    rel: &str,
    mode: Mode,
) -> Result<PathBuf, CtlError> {
    let (dirs, root, rel) = (
        ctx.ctl.confinement.clone(),
        root.to_path_buf(),
        rel.to_string(),
    );
    read_ctl(ctx, None, move || {
        confine_blocking(&dirs, &root, &rel, mode)
    })
    .await
}

pub(crate) async fn confine_relative(
    ctx: &DaemonContext,
    root: &Path,
    rel: &str,
    mode: Mode,
) -> Result<(PathBuf, String), CtlError> {
    let (dirs, root, rel) = (
        ctx.ctl.confinement.clone(),
        root.to_path_buf(),
        rel.to_string(),
    );
    read_ctl(ctx, None, move || {
        let confined = confine_blocking(&dirs, &root, &rel, mode)?;
        let relative = relative_to(&root, &confined);
        Ok((confined, relative))
    })
    .await
}

pub(crate) fn relative_to(root: &Path, target: &Path) -> String {
    let root = dunce::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    target
        .strip_prefix(&root)
        .unwrap_or(target)
        .to_string_lossy()
        .into_owned()
}

/// Core errors carry their category as a `tag:` prefix or a well-known phrase; the envelope
/// reason is what an agent branches on.
pub(crate) fn retag(error: CtlError) -> CtlError {
    retag_with(error, false)
}

/// A read that timed out is safe to repeat. An effect that reports "timed out" (a push over a
/// dead connection) may have partly run, so it keeps `failed` instead of suggesting a retry.
pub(crate) fn retag_read(error: CtlError) -> CtlError {
    retag_with(error, true)
}

fn retag_with(error: CtlError, read: bool) -> CtlError {
    if error.reason != "failed" {
        return error;
    }
    let message = error.message.clone();
    for (prefix, reason) in [("not_text:", "not_text"), ("too_large:", "too_large")] {
        if let Some(rest) = message.strip_prefix(prefix) {
            return CtlError::new(reason, rest.trim().to_string());
        }
    }
    if message.starts_with("unknown editor:") {
        return CtlError::new("unknown_editor", message);
    }
    if message.contains("not found in PATH") {
        return CtlError::new("editor_unavailable", message);
    }
    if read && message.contains("timed out") {
        return CtlError::new("command_timeout", message);
    }
    if message.contains("path escapes") {
        return CtlError::new("path_denied", message);
    }
    error
}

#[cfg(test)]
#[path = "util_tests.rs"]
mod tests;
