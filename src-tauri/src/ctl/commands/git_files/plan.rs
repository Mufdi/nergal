use std::path::PathBuf;

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::emit_domain;
use super::util::*;
use crate::agents::PlanCapability;
use crate::commands::plans as core;
use crate::ctl::CtlError;
use crate::ctl::confine::{self, Mode};
use crate::mcp::{CallerInfo, DaemonContext};

pub(super) async fn run(
    name: &str,
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
    pin: Option<&Value>,
) -> Option<Out> {
    Some(match name {
        "plan.get" => get(ctx, caller, args, pin).await,
        "plan.list" => list(ctx, caller, args, pin).await,
        "plan.diff" => diff(ctx, caller, args, pin).await,
        "plan.load" => load(ctx, caller, args, pin).await,
        "plan.save" => save(ctx, caller, args, pin).await,
        "plan.approve" => decide(ctx, caller, args, pin, true).await,
        "plan.reject" => decide(ctx, caller, args, pin, false).await,
        _ => return None,
    })
}

pub(super) fn fingerprint(content: &str) -> String {
    let digest = Sha256::digest(content.as_bytes());
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

pub(super) struct ActivePlan {
    pub slot: &'static str,
    pub path: PathBuf,
    pub content: String,
}

pub(super) fn active_plan(ctx: &DaemonContext, session_id: &str) -> Option<ActivePlan> {
    let mut mgr = ctx.ctl.plans.lock().ok()?;
    let runtime = mgr.get_or_create(session_id);
    if let Some(plan) = runtime.review_plan.as_ref() {
        return Some(ActivePlan {
            slot: "review",
            path: plan.path.clone(),
            content: plan.content.clone(),
        });
    }
    runtime.current_plan.as_ref().map(|plan| ActivePlan {
        slot: "current",
        path: plan.path.clone(),
        content: plan.content.clone(),
    })
}

pub(super) fn pending_decision(ctx: &DaemonContext, session_id: &str) -> Option<PathBuf> {
    ctx.agents.claude_code.peek_pending_plan_fifo(session_id)
}

async fn get(ctx: &DaemonContext, caller: &CallerInfo, args: &Value, pin: Option<&Value>) -> Out {
    let target = session(ctx, caller, args, pin)?;
    let (plans, id) = (ctx.ctl.plans.clone(), target.id.clone());
    let plan = read(ctx, None, move || core::plan_get_core(&plans, &id)).await?;
    let pending = pending_decision(ctx, &target.id).is_some();
    Ok(match plan {
        Some(plan) => json!({
            "session_id": target.id,
            "path": plan.path,
            "content": plan.content,
            "has_edits": plan.has_edits,
            "pending_review": pending,
        }),
        None => json!({
            "session_id": target.id,
            "path": null,
            "content": null,
            "has_edits": false,
            "pending_review": pending,
        }),
    })
}

async fn list(ctx: &DaemonContext, caller: &CallerInfo, args: &Value, pin: Option<&Value>) -> Out {
    let target = session(ctx, caller, args, pin)?;
    let (db, agents, id) = (db(ctx), ctx.agents.clone(), target.id.clone());
    let plans = read(ctx, Some(&target.cwd), move || {
        core::session_plans_core(&db, &agents, &id)
    })
    .await?;
    Ok(with_session(json_of(&plans)?, &target.id))
}

async fn diff(ctx: &DaemonContext, caller: &CallerInfo, args: &Value, pin: Option<&Value>) -> Out {
    let target = session(ctx, caller, args, pin)?;
    let (plans, id) = (ctx.ctl.plans.clone(), target.id.clone());
    let diff = read(ctx, None, move || core::plan_diff_core(&plans, &id)).await?;
    Ok(json!({"session_id": target.id, "diff": diff}))
}

async fn session_plans_dir(
    ctx: &DaemonContext,
    session_id: &str,
) -> Result<Option<PathBuf>, CtlError> {
    let (db, agents, id) = (db(ctx), ctx.agents.clone(), session_id.to_string());
    let capability = read(ctx, None, move || {
        core::resolve_session_plan_capability(&db, &agents, &id)
    })
    .await?;
    Ok(match capability {
        Some((_, PlanCapability::FileBased { dir, .. })) => Some(dir),
        _ => None,
    })
}

async fn load(ctx: &DaemonContext, caller: &CallerInfo, args: &Value, pin: Option<&Value>) -> Out {
    let target = session(ctx, caller, args, pin)?;
    let manager_dir = ctx
        .ctl
        .plans
        .lock()
        .map(|mgr| mgr.plans_dir().to_path_buf())
        .map_err(|_| CtlError::new("internal", "the plan state is poisoned"))?;
    let session_dir = session_plans_dir(ctx, &target.id).await?;
    let roots = confine::protected_roots_from(&ctx.ctl.confinement);
    let path = need(args, "path")?;
    let mut denied = None;
    let mut confined = None;
    for base in session_dir.iter().chain(std::iter::once(&manager_dir)) {
        match confine::resolve_confined_with(
            &roots,
            &ctx.ctl.confinement,
            base,
            path,
            Mode::Read,
            Some(base),
        ) {
            Ok(found) => {
                confined = Some(found);
                break;
            }
            Err(error) => denied = denied.or(Some(error)),
        }
    }
    let confined = match (confined, denied) {
        (Some(found), _) => found,
        (None, Some(error)) => return Err(error),
        (None, None) => return Err(CtlError::new("path_denied", "that path is protected")),
    };
    let (plans, id) = (ctx.ctl.plans.clone(), target.id.clone());
    let plan = effect(None, move || core::plan_load_core(&plans, &id, &confined)).await?;
    Ok(with_session(json_of(&plan)?, &target.id))
}

async fn save(ctx: &DaemonContext, caller: &CallerInfo, args: &Value, pin: Option<&Value>) -> Out {
    let target = session(ctx, caller, args, pin)?;
    let active = active_plan(ctx, &target.id)
        .ok_or_else(|| CtlError::new("no_plan", "this session has no plan to save into"))?;
    if let Some(pin) = pin.filter(|pin| pin.get("slot").is_some())
        && (pin["slot"] != json!(active.slot) || pin["path"] != json!(active.path))
    {
        return Err(CtlError::new(
            "target_changed",
            "the plan changed after the dialog was shown",
        ));
    }
    let content = need(args, "content")?.to_string();
    let (plans, id) = (ctx.ctl.plans.clone(), target.id.clone());
    let path = effect(None, move || core::plan_save_core(&plans, &id, &content)).await?;
    changed(ctx, "plans", &target.id);
    Ok(json!({"session_id": target.id, "path": path}))
}

fn feedback_text(caller: &CallerInfo, feedback: &str) -> String {
    format!(
        "Feedback from {} via nergal ctl:\n{feedback}",
        caller_kind(caller)
    )
}

async fn decide(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
    pin: Option<&Value>,
    approved: bool,
) -> Out {
    let target = session(ctx, caller, args, pin)?;
    let decision = pending_decision(ctx, &target.id).ok_or_else(|| {
        CtlError::new(
            "no_pending_review",
            "no plan review is waiting for a decision",
        )
    })?;
    if let Some(pin) = pin.filter(|pin| pin.get("decision_path").is_some()) {
        let sha = active_plan(ctx, &target.id).map(|plan| fingerprint(&plan.content));
        let same = pin["decision_path"] == json!(decision)
            && (!approved || Some(pin["sha256"].as_str().unwrap_or_default()) == sha.as_deref());
        if !same {
            return Err(CtlError::new(
                "plan_changed",
                "the plan under review changed after the dialog was shown",
            ));
        }
    }
    let feedback = (!approved)
        .then(|| {
            let text = need(args, "feedback")?;
            if text.trim().is_empty() {
                return Err(invalid("`plan.reject` needs feedback that is not blank"));
            }
            Ok(feedback_text(caller, text))
        })
        .transpose()?;
    let (plans, agents, id) = (ctx.ctl.plans.clone(), ctx.agents.clone(), target.id.clone());
    let path = decision.clone();
    effect(None, move || {
        core::submit_plan_decision_core(
            &plans,
            &agents,
            &id,
            &path.to_string_lossy(),
            approved,
            feedback.as_deref(),
            Some(&path),
        )
    })
    .await?;
    ctx.ctl.host.emit(
        "plan:decided",
        json!({"session_id": target.id, "approved": approved}),
    );
    emit_domain(&*ctx.ctl.host, "plans", Some(&target.id), None, None);
    Ok(json!({"session_id": target.id, "approved": approved}))
}
