use super::*;
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ActivityEntry {
    pub id: i64,
    pub ts_ms: i64,
    pub transport: String,
    pub caller_kind: String,
    pub caller_session_id: Option<String>,
    pub caller_label: String,
    pub command: String,
    pub args_summary: String,
    pub destructive: bool,
    pub confirmation: String,
    pub outcome: String,
    pub error_reason: Option<String>,
    pub duration_ms: i64,
}

impl Database {
    pub fn insert_agent_activity(&self, _entry: &ActivityEntry) -> Result<i64> {
        unimplemented!("agent-control-foundation 1.3: insert and prune to 5000")
    }

    pub fn list_agent_activity(
        &self,
        _limit: usize,
        _before_id: Option<i64>,
    ) -> Result<Vec<ActivityEntry>> {
        unimplemented!("agent-control-foundation 1.3: newest first, paged by before_id")
    }
}

#[cfg(test)]
#[path = "agent_activity_tests.rs"]
mod tests;
