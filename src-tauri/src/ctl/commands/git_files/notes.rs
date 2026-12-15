use serde_json::{Value, json};

use super::emit_domain;
use super::pins::{ids_fingerprint, set_changed};
use super::util::*;
use crate::mcp::{CallerInfo, DaemonContext};

const MAX_NOTES_PER_TARGET: usize = 200;
const MAX_SPEC_NOTES_TOTAL: i64 = 2000;

fn pinned(pin: Option<&Value>, key: &str) -> Option<String> {
    pin.and_then(|pin| pin.get(key))
        .and_then(Value::as_str)
        .map(str::to_string)
}

fn global_meta(caller: &CallerInfo) -> String {
    json!({
        "parentTagName": "",
        "parentIndex": 0,
        "textOffset": 0,
        "origin": caller_origin(caller),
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
        "annotation.list" => annotation_list(ctx, caller, args, pin).await,
        "annotation.add" => annotation_add(ctx, caller, args, pin).await,
        "annotation.delete" => annotation_delete(ctx, caller, args, pin).await,
        "annotation.clear" => annotation_clear(ctx, caller, args, pin).await,
        "spec-annotation.list" => spec_list(ctx, args).await,
        "spec-annotation.add" => spec_add(ctx, caller, args).await,
        "spec-annotation.delete" => spec_delete(ctx, args).await,
        "spec-annotation.clear" => spec_clear(ctx, args, pin).await,
        "spec-annotation.counts" => spec_counts(ctx, args).await,
        "task.list" => task_list(ctx, caller, args, pin).await,
        "task.clear-completed" => task_change(ctx, caller, args, pin, TaskChange::Completed).await,
        "task.delete" => task_change(ctx, caller, args, pin, TaskChange::One).await,
        "task.delete-all" => task_change(ctx, caller, args, pin, TaskChange::All).await,
        _ => return None,
    };
    Some(result)
}

fn annotations_changed(ctx: &DaemonContext, session_id: Option<&str>, extra: Value) {
    emit_domain(&*ctx.ctl.host, "annotations", session_id, None, Some(extra));
}

fn too_many(what: &str) -> crate::ctl::CtlError {
    crate::ctl::CtlError::new(
        "too_large",
        format!(
            "{what} already holds {MAX_NOTES_PER_TARGET} notes. Fix: delete some before adding more"
        ),
    )
}

async fn too_many_spec_notes(ctx: &DaemonContext, key: &str) -> crate::ctl::CtlError {
    let lookup = key.to_string();
    let here = db_read(ctx, move |db| Ok(db.get_spec_annotations(&lookup)?.len()))
        .await
        .unwrap_or(0);
    if here >= MAX_NOTES_PER_TARGET {
        return too_many("this spec");
    }
    crate::ctl::CtlError::new(
        "too_large",
        format!(
            "the spec notes already total {MAX_SPEC_NOTES_TOTAL}. Fix: delete some before adding more"
        ),
    )
}

async fn annotation_list(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
    pin: Option<&Value>,
) -> Out {
    let target = session(ctx, caller, args, pin).await?;
    let id = target.id.clone();
    let rows = db_read(ctx, move |db| db.get_annotations(&id)).await?;
    Ok(json!({"session_id": target.id, "annotations": rows}))
}

async fn annotation_add(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
    pin: Option<&Value>,
) -> Out {
    let target = session(ctx, caller, args, pin).await?;
    let id = uuid::Uuid::new_v4().to_string();
    let (kind, anchor, content) = (
        need(args, "type")?.to_string(),
        need(args, "target")?.to_string(),
        need(args, "content")?.to_string(),
    );
    let meta = global_meta(caller);
    let (note_id, session_id) = (id.clone(), target.id.clone());
    let stored = db_effect(ctx, move |db| {
        if db.get_annotations(&session_id)?.len() >= MAX_NOTES_PER_TARGET {
            return Ok(false);
        }
        db.save_annotation(
            &note_id,
            &session_id,
            &kind,
            &anchor,
            &content,
            &meta,
            &meta,
        )?;
        Ok(true)
    })
    .await?;
    if !stored {
        return Err(too_many("this session's plan"));
    }
    annotations_changed(ctx, Some(&target.id), json!({}));
    Ok(json!({"session_id": target.id, "id": id}))
}

async fn annotation_clear(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
    pin: Option<&Value>,
) -> Out {
    let target = session(ctx, caller, args, pin).await?;
    let id = target.id.clone();
    let shown = pinned(pin, "notes_sha");
    let cleared = db_effect(ctx, move |db| {
        let now = ids_fingerprint(db.get_annotations(&id)?.iter().map(|n| n.id.as_str()));
        if shown.is_some_and(|shown| shown != now) {
            return Ok(false);
        }
        db.clear_annotations(&id)?;
        Ok(true)
    })
    .await?;
    if !cleared {
        return Err(set_changed("the plan notes"));
    }
    annotations_changed(ctx, Some(&target.id), json!({"cleared": true}));
    Ok(json!({"session_id": target.id}))
}

fn unknown_annotation(id: &str) -> crate::ctl::CtlError {
    invalid(format!("no annotation `{id}` exists in this target"))
}

async fn annotation_delete(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
    pin: Option<&Value>,
) -> Out {
    let target = session(ctx, caller, args, pin).await?;
    let id = need(args, "id")?.to_string();
    let (note, owner_id) = (id.clone(), target.id.clone());
    let deleted = db_effect(ctx, move |db| {
        if db.annotation_session(&note)?.as_deref() != Some(owner_id.as_str()) {
            return Ok(false);
        }
        db.delete_annotation(&note)?;
        Ok(true)
    })
    .await?;
    if !deleted {
        return Err(unknown_annotation(&id));
    }
    annotations_changed(ctx, Some(&target.id), json!({"deleted_id": id}));
    Ok(json!({"session_id": target.id, "id": id}))
}

async fn spec_delete(ctx: &DaemonContext, args: &Value) -> Out {
    let id = need(args, "id")?.to_string();
    let note = id.clone();
    let key = db_effect(ctx, move |db| {
        let key = db.spec_annotation_key(&note)?;
        if key.is_some() {
            db.delete_spec_annotation(&note)?;
        }
        Ok(key)
    })
    .await?
    .ok_or_else(|| unknown_annotation(&id))?;
    annotations_changed(ctx, None, json!({"spec_key": key, "deleted_id": id}));
    Ok(json!({"spec_key": key, "id": id}))
}

async fn spec_list(ctx: &DaemonContext, args: &Value) -> Out {
    let key = need(args, "spec_key")?.to_string();
    let lookup = key.clone();
    let rows = db_read(ctx, move |db| db.get_spec_annotations(&lookup)).await?;
    Ok(json!({"spec_key": key, "annotations": rows}))
}

async fn spec_add(ctx: &DaemonContext, caller: &CallerInfo, args: &Value) -> Out {
    let id = uuid::Uuid::new_v4().to_string();
    let key = need(args, "spec_key")?.to_string();
    let (kind, anchor, content) = (
        need(args, "type")?.to_string(),
        need(args, "target")?.to_string(),
        need(args, "content")?.to_string(),
    );
    let meta = global_meta(caller);
    let (note_id, spec_key) = (id.clone(), key.clone());
    let stored = db_effect(ctx, move |db| {
        if db.get_spec_annotations(&spec_key)?.len() >= MAX_NOTES_PER_TARGET {
            return Ok(false);
        }
        let total: i64 = db
            .count_spec_annotations_under("")?
            .iter()
            .map(|(_, count)| count)
            .sum();
        if total >= MAX_SPEC_NOTES_TOTAL {
            return Ok(false);
        }
        db.save_spec_annotation(&note_id, &spec_key, &kind, &anchor, &content, &meta, &meta)?;
        Ok(true)
    })
    .await?;
    if !stored {
        return Err(too_many_spec_notes(ctx, &key).await);
    }
    annotations_changed(ctx, None, json!({"spec_key": key}));
    Ok(json!({"spec_key": key, "id": id}))
}

async fn spec_clear(ctx: &DaemonContext, args: &Value, pin: Option<&Value>) -> Out {
    let key = need(args, "spec_key")?.to_string();
    let lookup = key.clone();
    let shown = pinned(pin, "notes_sha");
    let cleared = db_effect(ctx, move |db| {
        let now = ids_fingerprint(
            db.get_spec_annotations(&lookup)?
                .iter()
                .map(|n| n.id.as_str()),
        );
        if shown.is_some_and(|shown| shown != now) {
            return Ok(false);
        }
        db.clear_spec_annotations(&lookup)?;
        Ok(true)
    })
    .await?;
    if !cleared {
        return Err(set_changed("the spec notes"));
    }
    annotations_changed(ctx, None, json!({"spec_key": key, "cleared": true}));
    Ok(json!({"spec_key": key}))
}

async fn spec_counts(ctx: &DaemonContext, args: &Value) -> Out {
    let prefix = need(args, "prefix")?.to_string();
    let counts = db_read(ctx, move |db| db.count_spec_annotations_under(&prefix)).await?;
    Ok(json!({"counts": counts}))
}

async fn task_list(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
    pin: Option<&Value>,
) -> Out {
    let target = session(ctx, caller, args, pin).await?;
    let id = target.id.clone();
    let tasks = db_read(ctx, move |db| db.get_visible_tasks(&id)).await?;
    Ok(json!({"session_id": target.id, "tasks": tasks}))
}

enum TaskChange {
    Completed,
    One,
    All,
}

async fn task_change(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
    pin: Option<&Value>,
    change: TaskChange,
) -> Out {
    let target = session(ctx, caller, args, pin).await?;
    let task_id = matches!(change, TaskChange::One)
        .then(|| need(args, "task_id").map(str::to_string))
        .transpose()?;
    let id = target.id.clone();
    let (all_shown, done_shown) = (pinned(pin, "tasks_sha"), pinned(pin, "completed_sha"));
    let applied = db_effect(ctx, move |db| {
        let tasks = db.get_visible_tasks(&id)?;
        let all = ids_fingerprint(tasks.iter().map(|t| t.id.as_str()));
        let done = ids_fingerprint(
            tasks
                .iter()
                .filter(|t| t.status == crate::tasks::TaskStatus::Completed)
                .map(|t| t.id.as_str()),
        );
        let (shown, now) = match &change {
            TaskChange::Completed => (done_shown, done),
            TaskChange::All => (all_shown, all),
            TaskChange::One => (None, all),
        };
        if shown.is_some_and(|shown| shown != now) {
            return Ok(false);
        }
        match (&change, task_id.as_deref()) {
            (TaskChange::Completed, _) => db.mark_completed_tasks_deleted(&id)?,
            (TaskChange::One, Some(task)) => db.mark_task_deleted(&id, task)?,
            _ => db.mark_all_tasks_deleted(&id)?,
        }
        Ok(true)
    })
    .await?;
    if !applied {
        return Err(set_changed("the task list"));
    }
    changed(ctx, "tasks", &target.id);
    Ok(json!({"session_id": target.id}))
}
