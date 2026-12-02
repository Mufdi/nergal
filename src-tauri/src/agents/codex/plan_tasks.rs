use std::collections::HashSet;

use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::agents::AgentId;
use crate::db::Database;
use crate::tasks::{Task, TaskStatus};

const ID_PREFIX: &str = "codex-plan:";

pub fn plan_tasks_from_input(session_id: &str, tool_input: &Value) -> Option<Vec<Task>> {
    let args = resolve_arguments(tool_input)?;
    let items = args.get("plan")?.as_array()?;
    let mut occurrences: std::collections::HashMap<String, usize> = Default::default();
    let mut tasks = Vec::with_capacity(items.len());
    for item in items {
        let Some(step) = item.get("step").and_then(Value::as_str) else {
            continue;
        };
        let step = step.trim();
        let digest = Sha256::digest(step.as_bytes());
        let hash: String = digest[..4].iter().map(|b| format!("{b:02x}")).collect();
        let n = occurrences.entry(hash.clone()).or_insert(0);
        let id = format!("{ID_PREFIX}{session_id}:{hash}:{n}");
        *n += 1;
        let status = match item.get("status").and_then(Value::as_str) {
            Some("completed") => TaskStatus::Completed,
            Some("in_progress") => TaskStatus::InProgress,
            _ => TaskStatus::Pending,
        };
        tasks.push(Task {
            id,
            subject: step.to_string(),
            description: String::new(),
            status,
            active_form: None,
            blocked_by: Vec::new(),
        });
    }
    if tasks.is_empty() && !items.is_empty() {
        return None;
    }
    Some(tasks)
}

fn resolve_arguments(tool_input: &Value) -> Option<Value> {
    if tool_input.get("plan").is_some_and(Value::is_array) {
        return Some(tool_input.clone());
    }
    let encoded = match tool_input {
        Value::String(s) => s.as_str(),
        other => other.get("arguments")?.as_str()?,
    };
    let parsed: Value = serde_json::from_str(encoded).ok()?;
    parsed
        .get("plan")
        .is_some_and(Value::is_array)
        .then_some(parsed)
}

pub fn codex_plan_applies(
    session_agent_id: &str,
    payload_agent_id: Option<&str>,
    tool_name: &str,
) -> bool {
    tool_name == "update_plan"
        && session_agent_id == AgentId::codex().as_str()
        && payload_agent_id.is_none()
}

pub fn apply_codex_plan(db: &Database, session_id: &str, tasks: Vec<Task>) -> Vec<Task> {
    let incoming: HashSet<&str> = tasks.iter().map(|t| t.id.as_str()).collect();
    let tombstoned: HashSet<String> = db
        .get_tombstoned_task_ids(session_id)
        .unwrap_or_default()
        .into_iter()
        .collect();

    let mut dropped: Vec<String> = db
        .get_visible_tasks(session_id)
        .unwrap_or_default()
        .into_iter()
        .map(|t| t.id)
        .filter(|id| id.starts_with(ID_PREFIX) && !incoming.contains(id.as_str()))
        .collect();
    dropped.extend(
        tombstoned
            .iter()
            .filter(|id| id.starts_with(ID_PREFIX) && !incoming.contains(id.as_str()))
            .cloned(),
    );
    if !dropped.is_empty()
        && let Err(e) = db.delete_task_rows(session_id, &dropped)
    {
        tracing::warn!("codex plan: failed to remove dropped steps: {e}");
    }

    let mut visible = Vec::with_capacity(tasks.len());
    for task in tasks {
        if tombstoned.contains(&task.id) {
            continue;
        }
        if let Err(e) = db.upsert_task(session_id, &task) {
            tracing::warn!("codex plan: failed to upsert step: {e}");
        }
        visible.push(task);
    }
    visible
}

#[cfg(test)]
#[path = "plan_tasks_tests.rs"]
mod tests;
