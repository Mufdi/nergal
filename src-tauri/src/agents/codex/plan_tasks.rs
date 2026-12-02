use serde_json::Value;

use crate::db::Database;
use crate::tasks::Task;

pub fn plan_tasks_from_input(_session_id: &str, _tool_input: &Value) -> Option<Vec<Task>> {
    None
}

pub fn codex_plan_applies(
    _session_agent_id: &str,
    _payload_agent_id: Option<&str>,
    _tool_name: &str,
) -> bool {
    false
}

pub fn apply_codex_plan(_db: &Database, _session_id: &str, _tasks: Vec<Task>) -> Vec<Task> {
    Vec::new()
}

#[cfg(test)]
#[path = "plan_tasks_tests.rs"]
mod tests;
