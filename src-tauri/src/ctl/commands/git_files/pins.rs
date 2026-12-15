use std::path::Path;

use serde_json::{Value, json};

use super::plan::fingerprint;
use super::util::*;
use crate::ctl::CtlError;
use crate::ctl::commands::resolve::ResolvedSession;
use crate::mcp::DaemonContext;

pub(super) struct RepoState {
    pub head: String,
    pub subject: String,
    pub branch: String,
    pub merge_head: String,
    pub target: String,
}

fn git_line(cwd: &Path, args: &[&str]) -> String {
    crate::worktree::git()
        .args(args)
        .current_dir(cwd)
        .output()
        .ok()
        .filter(|out| out.status.success())
        .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_string())
        .unwrap_or_default()
}

pub(super) fn repo_state(cwd: &Path, target: Option<&str>) -> RepoState {
    RepoState {
        head: git_line(cwd, &["rev-parse", "HEAD"]),
        subject: git_line(cwd, &["log", "-1", "--format=%s"]),
        branch: git_line(cwd, &["rev-parse", "--abbrev-ref", "HEAD"]),
        merge_head: git_line(cwd, &["rev-parse", "-q", "--verify", "MERGE_HEAD"]),
        target: target
            .map(|name| {
                git_line(
                    cwd,
                    &["rev-parse", "-q", "--verify", &format!("refs/heads/{name}")],
                )
            })
            .unwrap_or_default(),
    }
}

pub(super) async fn state_pooled(
    ctx: &DaemonContext,
    cwd: &Path,
    target: Option<String>,
) -> Result<RepoState, CtlError> {
    let dir = cwd.to_path_buf();
    read(ctx, Some(cwd), move || {
        Ok(repo_state(&dir, target.as_deref()))
    })
    .await
}

pub(super) fn publish_pin(state: &RepoState) -> Value {
    json!({
        "head": state.head,
        "branch_now": state.branch,
        "merge_head": state.merge_head,
        "target_oid": state.target,
    })
}

pub(super) fn changed_after_dialog() -> CtlError {
    CtlError::new(
        "target_changed",
        "the repository changed after the dialog was shown",
    )
}

/// What a publishing command sends is the commit and branch the dialog named, not whatever HEAD
/// is when the user clicks Allow.
pub(super) async fn check_publish(
    ctx: &DaemonContext,
    target: &ResolvedSession,
    args: &Value,
    pin: Option<&Value>,
) -> Result<(), CtlError> {
    let Some(pin) = pin.filter(|pin| pin.get("head").is_some()) else {
        return Ok(());
    };
    let into = arg_str(args, "target_branch").map(str::to_string);
    let now = state_pooled(ctx, &target.cwd, into).await?;
    if pin_matches(pin, &now) {
        return Ok(());
    }
    Err(changed_after_dialog())
}

fn pin_matches(pin: &Value, now: &RepoState) -> bool {
    let wanted = publish_pin(now);
    ["head", "branch_now", "merge_head", "target_oid"]
        .iter()
        .all(|key| pin[*key] == wanted[*key])
}

pub(super) struct StashRow {
    pub sha: String,
    pub subject: String,
}

pub(super) fn stash_row(cwd: &Path, index: u32) -> Option<StashRow> {
    let listing = git_line(cwd, &["stash", "list", "--format=%H%x09%gs"]);
    let line = listing.lines().nth(usize::try_from(index).ok()?)?;
    let (sha, subject) = line.split_once('\t')?;
    Some(StashRow {
        sha: sha.to_string(),
        subject: subject.to_string(),
    })
}

pub(super) async fn check_stash(
    ctx: &DaemonContext,
    target: &ResolvedSession,
    index: u32,
    pin: Option<&Value>,
) -> Result<(), CtlError> {
    let Some(wanted) = pin
        .and_then(|pin| pin.get("stash_sha"))
        .and_then(Value::as_str)
    else {
        return Ok(());
    };
    let cwd = target.cwd.clone();
    let row = read(ctx, Some(&target.cwd), move || Ok(stash_row(&cwd, index))).await?;
    if row.is_some_and(|row| row.sha == wanted) {
        return Ok(());
    }
    Err(CtlError::new(
        "target_changed",
        "the stash at that index changed after the dialog was shown",
    ))
}

pub(super) fn ids_fingerprint<'a>(ids: impl Iterator<Item = &'a str>) -> String {
    let mut sorted: Vec<&str> = ids.collect();
    sorted.sort_unstable();
    fingerprint(&sorted.join("\n"))
}

pub(super) fn set_changed(what: &str) -> CtlError {
    CtlError::new(
        "target_changed",
        format!("{what} changed after the dialog was shown"),
    )
}

/// The dialog named the path after symlinks resolved; a link repointed since then would write
/// somewhere the user never saw.
pub(super) fn check_path(relative: &str, pin: Option<&Value>) -> Result<(), CtlError> {
    match pin.and_then(|pin| pin.get("path")).and_then(Value::as_str) {
        Some(shown) if shown != relative => Err(CtlError::new(
            "target_changed",
            "the path resolves somewhere else than the dialog showed",
        )),
        _ => Ok(()),
    }
}
