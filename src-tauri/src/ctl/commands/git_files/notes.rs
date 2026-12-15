use serde_json::{Value, json};

use super::emit_domain;
use super::util::*;
use crate::ctl::commands::common::failed;
use crate::mcp::{CallerInfo, DaemonContext};

fn global_meta(caller: &CallerInfo) -> String {
    json!({
        "parentTagName": "",
        "parentIndex": 0,
        "textOffset": 0,
        "origin": caller_kind(caller),
    })
    .to_string()
}

pub(super) async fn run(
    name: &str,
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
    pin: Option<&Value>,
) -> Option<Out> {
    let result = match name {
        "annotation.list" => annotation_list(ctx, caller, args, pin),
        "annotation.add" => annotation_add(ctx, caller, args, pin),
        "annotation.delete" => annotation_delete(ctx, caller, args, pin),
        "annotation.clear" => annotation_clear(ctx, caller, args, pin),
        "spec-annotation.list" => spec_list(ctx, args),
        "spec-annotation.add" => spec_add(ctx, caller, args),
        "spec-annotation.delete" => spec_delete(ctx, args),
        "spec-annotation.clear" => spec_clear(ctx, args),
        "spec-annotation.counts" => spec_counts(ctx, args),
        "task.list" => task_list(ctx, caller, args, pin),
        "task.clear-completed" => task_change(ctx, caller, args, pin, TaskChange::Completed),
        "task.delete" => task_change(ctx, caller, args, pin, TaskChange::One),
        "task.delete-all" => task_change(ctx, caller, args, pin, TaskChange::All),
        _ => return None,
    };
    Some(result)
}

fn annotations_changed(ctx: &DaemonContext, session_id: Option<&str>, extra: Value) {
    emit_domain(&*ctx.ctl.host, "annotations", session_id, None, Some(extra));
}

fn annotation_list(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
    pin: Option<&Value>,
) -> Out {
    let target = session(ctx, caller, args, pin)?;
    let rows = ctx
        .with_db(|db| db.get_annotations(&target.id))
        .map_err(crate::ctl::commands::common::failed)?;
    Ok(json!({"session_id": target.id, "annotations": rows}))
}

fn annotation_add(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
    pin: Option<&Value>,
) -> Out {
    let target = session(ctx, caller, args, pin)?;
    let id = uuid::Uuid::new_v4().to_string();
    let (kind, anchor, content) = (
        need(args, "type")?,
        need(args, "target")?,
        need(args, "content")?,
    );
    let meta = global_meta(caller);
    ctx.with_db(|db| db.save_annotation(&id, &target.id, kind, anchor, content, &meta, &meta))
        .map_err(failed)?;
    annotations_changed(ctx, Some(&target.id), json!({}));
    Ok(json!({"session_id": target.id, "id": id}))
}

fn annotation_clear(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
    pin: Option<&Value>,
) -> Out {
    let target = session(ctx, caller, args, pin)?;
    ctx.with_db(|db| db.clear_annotations(&target.id))
        .map_err(failed)?;
    annotations_changed(ctx, Some(&target.id), json!({"cleared": true}));
    Ok(json!({"session_id": target.id}))
}

fn unknown_annotation(id: &str) -> crate::ctl::CtlError {
    invalid(format!("no annotation `{id}` exists in this target"))
}

fn annotation_delete(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
    pin: Option<&Value>,
) -> Out {
    let target = session(ctx, caller, args, pin)?;
    let id = need(args, "id")?;
    let owner = ctx
        .with_db(|db| db.annotation_session(id))
        .map_err(failed)?;
    if owner.as_deref() != Some(target.id.as_str()) {
        return Err(unknown_annotation(id));
    }
    ctx.with_db(|db| db.delete_annotation(id)).map_err(failed)?;
    annotations_changed(ctx, Some(&target.id), json!({"deleted_id": id}));
    Ok(json!({"session_id": target.id, "id": id}))
}

fn spec_delete(ctx: &DaemonContext, args: &Value) -> Out {
    let id = need(args, "id")?;
    let key = ctx
        .with_db(|db| db.spec_annotation_key(id))
        .map_err(failed)?
        .ok_or_else(|| unknown_annotation(id))?;
    ctx.with_db(|db| db.delete_spec_annotation(id))
        .map_err(failed)?;
    annotations_changed(ctx, None, json!({"spec_key": key, "deleted_id": id}));
    Ok(json!({"spec_key": key, "id": id}))
}

fn spec_list(ctx: &DaemonContext, args: &Value) -> Out {
    let key = need(args, "spec_key")?;
    let rows = ctx
        .with_db(|db| db.get_spec_annotations(key))
        .map_err(failed)?;
    Ok(json!({"spec_key": key, "annotations": rows}))
}

fn spec_add(ctx: &DaemonContext, caller: &CallerInfo, args: &Value) -> Out {
    let id = uuid::Uuid::new_v4().to_string();
    let key = need(args, "spec_key")?;
    let (kind, anchor, content) = (
        need(args, "type")?,
        need(args, "target")?,
        need(args, "content")?,
    );
    let meta = global_meta(caller);
    ctx.with_db(|db| db.save_spec_annotation(&id, key, kind, anchor, content, &meta, &meta))
        .map_err(failed)?;
    annotations_changed(ctx, None, json!({"spec_key": key}));
    Ok(json!({"spec_key": key, "id": id}))
}

fn spec_clear(ctx: &DaemonContext, args: &Value) -> Out {
    let key = need(args, "spec_key")?;
    ctx.with_db(|db| db.clear_spec_annotations(key))
        .map_err(failed)?;
    annotations_changed(ctx, None, json!({"spec_key": key, "cleared": true}));
    Ok(json!({"spec_key": key}))
}

fn spec_counts(ctx: &DaemonContext, args: &Value) -> Out {
    let prefix = need(args, "prefix")?;
    let counts = ctx
        .with_db(|db| db.count_spec_annotations_under(prefix))
        .map_err(failed)?;
    Ok(json!({"counts": counts}))
}

fn task_list(ctx: &DaemonContext, caller: &CallerInfo, args: &Value, pin: Option<&Value>) -> Out {
    let target = session(ctx, caller, args, pin)?;
    let tasks = ctx
        .with_db(|db| db.get_visible_tasks(&target.id))
        .map_err(failed)?;
    Ok(json!({"session_id": target.id, "tasks": tasks}))
}

enum TaskChange {
    Completed,
    One,
    All,
}

fn task_change(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
    pin: Option<&Value>,
    change: TaskChange,
) -> Out {
    let target = session(ctx, caller, args, pin)?;
    let task_id = matches!(change, TaskChange::One)
        .then(|| need(args, "task_id"))
        .transpose()?;
    ctx.with_db(|db| match (&change, task_id) {
        (TaskChange::Completed, _) => db.mark_completed_tasks_deleted(&target.id),
        (TaskChange::One, Some(task)) => db.mark_task_deleted(&target.id, task),
        _ => db.mark_all_tasks_deleted(&target.id),
    })
    .map_err(failed)?;
    changed(ctx, "tasks", &target.id);
    Ok(json!({"session_id": target.id}))
}
