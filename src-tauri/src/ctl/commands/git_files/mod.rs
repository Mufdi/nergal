use serde_json::{Map, Value, json};

use crate::ctl::CtlError;
use crate::ctl::host::CtlHost;
use crate::mcp::{CallerInfo, DaemonContext};

mod branch;
mod cleanup;
mod conflict;
mod file;
mod git;
mod merge;
mod notes;
mod openspec;
mod pins;
mod plan;
pub mod prechecks;
mod rows;
mod search;
mod ship;
mod stash;
pub(crate) mod util;

pub use rows::GIT_FILES_REGISTRY as REGISTRY;
#[cfg(test)]
pub(super) use search::DB_FREE_AT_ENGINE_START;

fn selector_error(command: &str, why: &str) -> CtlError {
    CtlError::new("invalid_args", format!("`{command}` {why}"))
}

/// Checks the schema cannot express, run before any dialog: a hostile ref name or a bad
/// selector pair is refused here.
pub fn check_args(command: &str, args: &Value) -> Result<(), CtlError> {
    let text = |key: &str| args.get(key).and_then(Value::as_str);
    let has = |key: &str| args.get(key).is_some();
    let ref_fields: &[&str] = match command {
        "git.pull-target" => &["target"],
        "git.merge" | "ship.run" => &["target_branch"],
        "git.stash.branch" => &["branch_name"],
        "git.rename-branch" => &["new_name"],
        "branch.open-session" | "branch.commits" | "branch.delete" => &["branch"],
        _ => &[],
    };
    for field in ref_fields {
        if let Some(name) = text(field) {
            crate::ctl::commands::refs::validate_ref(name)?;
        }
    }
    if matches!(
        command,
        "branch.open-session" | "branch.commits" | "branch.delete"
    ) && let Some(name) = text("branch")
        && crate::worktree::local_branches::nergal_slug(name).is_none()
    {
        return Err(selector_error(
            command,
            &format!("needs a Nergal branch: {name} is not a Nergal branch name"),
        ));
    }
    if command.starts_with("spec-annotation.")
        && let Some(key) = text("spec_key")
        && !key
            .split_once('/')
            .is_some_and(|(c, p)| !c.is_empty() && !p.is_empty())
    {
        return Err(CtlError::new(
            "invalid_args",
            format!("`spec_key` must be `<change>/<path>`, got `{key}`"),
        ));
    }
    match command {
        "git.stage" | "git.unstage" => {
            let all = args.get("all") == Some(&Value::Bool(true));
            if has("path") == all {
                return Err(selector_error(
                    command,
                    "needs exactly one of `path` or `all: true`",
                ));
            }
        }
        "git.commit" if text("message").is_some_and(|m| m.trim().is_empty()) => {
            return Err(selector_error(command, "needs a message that is not blank"));
        }
        "plan.reject" if text("feedback").is_some_and(|f| f.trim().is_empty()) => {
            return Err(selector_error(command, "needs feedback that is not blank"));
        }
        "pr.checks" => {
            let by_session = has("session_id");
            let by_pr = has("workspace_id") || has("pr_number");
            if by_session && by_pr {
                return Err(selector_error(
                    command,
                    "takes `session_id` or `workspace_id` with `pr_number`, not both",
                ));
            }
            if has("workspace_id") != has("pr_number") {
                return Err(selector_error(
                    command,
                    "needs `workspace_id` and `pr_number` together",
                ));
            }
        }
        _ => {}
    }
    Ok(())
}

pub async fn dispatch(
    name: &str,
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
    pin: Option<&Value>,
    confirmed: bool,
) -> Option<Result<Value, CtlError>> {
    if let Some(done) = git::run(name, ctx, caller, args, pin).await {
        return Some(done);
    }
    if let Some(done) = stash::run(name, ctx, caller, args, pin).await {
        return Some(done);
    }
    if let Some(done) = merge::run(name, ctx, caller, args, pin).await {
        return Some(done);
    }
    if let Some(done) = branch::run(name, ctx, caller, args, pin, confirmed).await {
        return Some(done);
    }
    if let Some(done) = ship::run(name, ctx, caller, args, pin).await {
        return Some(done);
    }
    if let Some(done) = conflict::run(name, ctx, caller, args, pin).await {
        return Some(done);
    }
    if let Some(done) = plan::run(name, ctx, caller, args, pin).await {
        return Some(done);
    }
    if let Some(done) = notes::run(name, ctx, caller, args, pin).await {
        return Some(done);
    }
    if let Some(done) = openspec::run(name, ctx, caller, args, pin).await {
        return Some(done);
    }
    if let Some(done) = file::run(name, ctx, caller, args, pin).await {
        return Some(done);
    }
    search::run(name, ctx, caller, args).await
}

pub fn emit_domain(
    host: &dyn CtlHost,
    domain: &str,
    session_id: Option<&str>,
    workspace_id: Option<&str>,
    extra: Option<Value>,
) {
    let mut payload = Map::new();
    payload.insert("domain".into(), json!(domain));
    if let Some(id) = session_id {
        payload.insert("session_id".into(), json!(id));
    }
    if let Some(id) = workspace_id {
        payload.insert("workspace_id".into(), json!(id));
    }
    if let Some(Value::Object(extra)) = extra {
        payload.extend(extra);
    }
    host.emit("ctl:domain-changed", Value::Object(payload));
}

#[cfg(test)]
#[path = "domain_tests.rs"]
mod domain_tests;
