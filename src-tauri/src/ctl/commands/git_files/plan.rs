use std::path::PathBuf;

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::emit_domain;
use super::util::*;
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

async fn load(ctx: &DaemonContext, caller: &CallerInfo, args: &Value, pin: Option<&Value>) -> Out {
    let target = session(ctx, caller, args, pin)?;
    let plans_dir = ctx
        .ctl
        .plans
        .lock()
        .map(|mgr| mgr.plans_dir().to_path_buf())
        .map_err(|_| CtlError::new("internal", "the plan state is poisoned"))?;
    let roots = confine::protected_roots_from(&ctx.ctl.confinement);
    let confined = confine::resolve_confined_with(
        &roots,
        &ctx.ctl.confinement,
        &plans_dir,
        need(args, "path")?,
        Mode::Read,
        Some(&plans_dir),
    )?;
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
    let label = crate::ctl::redact::bounded_label(&caller.label);
    let who = if caller.session.is_some() {
        format!("agent session {label}")
    } else {
        format!("external terminal {label}")
    };
    format!("Feedback from {who} via nergal ctl:\n{feedback}")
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
        .then(|| need(args, "feedback").map(|text| feedback_text(caller, text)))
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
