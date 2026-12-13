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

const RETAINED_ROWS: i64 = 5000;

impl Database {
    pub fn insert_agent_activity(&self, entry: &ActivityEntry) -> Result<i64> {
        self.conn.execute(
            "INSERT INTO agent_activity (ts_ms, transport, caller_kind, caller_session_id, caller_label, command, args_summary, destructive, confirmation, outcome, error_reason, duration_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![
                entry.ts_ms,
                entry.transport,
                entry.caller_kind,
                entry.caller_session_id,
                entry.caller_label,
                entry.command,
                entry.args_summary,
                entry.destructive,
                entry.confirmation,
                entry.outcome,
                entry.error_reason,
                entry.duration_ms,
            ],
        )?;
        let id = self.conn.last_insert_rowid();
        self.conn.execute(
            "DELETE FROM agent_activity WHERE id <= ?1",
            [id - RETAINED_ROWS],
        )?;
        Ok(id)
    }

    pub fn list_agent_activity(
        &self,
        limit: usize,
        before_id: Option<i64>,
    ) -> Result<Vec<ActivityEntry>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, ts_ms, transport, caller_kind, caller_session_id, caller_label, command, args_summary, destructive, confirmation, outcome, error_reason, duration_ms
             FROM agent_activity WHERE id < ?1 ORDER BY id DESC LIMIT ?2",
        )?;
        let rows = stmt
            .query_map(params![before_id.unwrap_or(i64::MAX), limit as i64], |r| {
                Ok(ActivityEntry {
                    id: r.get(0)?,
                    ts_ms: r.get(1)?,
                    transport: r.get(2)?,
                    caller_kind: r.get(3)?,
                    caller_session_id: r.get(4)?,
                    caller_label: r.get(5)?,
                    command: r.get(6)?,
                    args_summary: r.get(7)?,
                    destructive: r.get(8)?,
                    confirmation: r.get(9)?,
                    outcome: r.get(10)?,
                    error_reason: r.get(11)?,
                    duration_ms: r.get(12)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }
}

#[cfg(test)]
#[path = "agent_activity_tests.rs"]
mod tests;
