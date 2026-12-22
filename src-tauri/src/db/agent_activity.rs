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

/// A stored row as the audit views read it: the entry plus the description of the process
/// that connected, which is recorded after the row and is not part of `ActivityEntry`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ActivityRow {
    #[serde(flatten)]
    pub entry: ActivityEntry,
    pub peer: Option<String>,
}

const RETAINED_ROWS: i64 = 5000;

/// A log full of `help` calls or refusals must not push a real action out of the user's audit
/// trail: rows of a mutating command that took effect are evicted last; a failed or refused call changed nothing.
/// Calls that reach another session or start an agent are evidence even when no dialog asked,
/// so a flood of cheap writes cannot prune them.
const EVIDENCE_COMMANDS: [&str; 5] = [
    "session.send",
    "session.create",
    "session.create-worktree",
    "session.resume",
    "worktree.auto-approve",
];

fn mutating_commands() -> Vec<&'static str> {
    crate::ctl::registry::registry()
        .iter()
        .filter(|spec| !spec.read_only)
        .map(|spec| spec.name)
        .chain(std::iter::once("worktree.auto-approve"))
        .collect()
}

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
        self.prune()?;
        Ok(id)
    }

    /// The peer process behind a call. It is kept off `ActivityEntry` because it is audit
    /// evidence, not something the panel lists.
    pub fn set_agent_activity_peer(&self, id: i64, peer: &str) -> Result<()> {
        self.conn.execute(
            "UPDATE agent_activity SET peer = ?1 WHERE id = ?2",
            params![peer, id],
        )?;
        Ok(())
    }

    #[cfg(test)]
    pub fn agent_activity_peer(&self, id: i64) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row("SELECT peer FROM agent_activity WHERE id = ?1", [id], |r| {
                r.get(0)
            })?)
    }

    fn prune(&self) -> Result<()> {
        let total: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM agent_activity", [], |r| r.get(0))?;
        let over = total - RETAINED_ROWS;
        if over <= 0 {
            return Ok(());
        }
        let mutating = mutating_commands();
        let marks = vec!["?"; mutating.len()].join(",");
        let evidence = EVIDENCE_COMMANDS
            .iter()
            .map(|name| format!("'{name}'"))
            .collect::<Vec<_>>()
            .join(",");
        // Rank 0 is noise, 1 a routine mutating call, 2 evidence: a destructive or user-confirmed
        // call, or one of EVIDENCE_COMMANDS. An agent can flood rank 1 with cheap writes, so it must never push rank 2 out.
        self.conn.execute(
            &format!(
                "DELETE FROM agent_activity WHERE id IN (
                     SELECT id FROM agent_activity
                     ORDER BY CASE
                         WHEN NOT (command IN ({marks}) AND outcome = 'ok') THEN 0
                         WHEN destructive = 1 OR confirmation = 'confirmed'
                              OR command IN ({evidence}) THEN 2
                         ELSE 1 END ASC, id ASC LIMIT ?)"
            ),
            rusqlite::params_from_iter(
                mutating
                    .iter()
                    .map(|name| rusqlite::types::Value::from(name.to_string()))
                    .chain(std::iter::once(rusqlite::types::Value::from(over))),
            ),
        )?;
        Ok(())
    }

    pub fn list_agent_activity(
        &self,
        limit: usize,
        before_id: Option<i64>,
    ) -> Result<Vec<ActivityEntry>> {
        Ok(self
            .list_agent_activity_rows(limit, before_id)?
            .into_iter()
            .map(|row| row.entry)
            .collect())
    }

    pub fn list_agent_activity_rows(
        &self,
        limit: usize,
        before_id: Option<i64>,
    ) -> Result<Vec<ActivityRow>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, ts_ms, transport, caller_kind, caller_session_id, caller_label, command, args_summary, destructive, confirmation, outcome, error_reason, duration_ms, peer
             FROM agent_activity WHERE id < ?1 ORDER BY id DESC LIMIT ?2",
        )?;
        let rows = stmt
            .query_map(params![before_id.unwrap_or(i64::MAX), limit as i64], |r| {
                Ok(ActivityRow {
                    peer: r.get(13)?,
                    entry: ActivityEntry {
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
                    },
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }
}

#[cfg(test)]
#[path = "agent_activity_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "agent_activity_rank_tests.rs"]
mod rank_tests;

#[cfg(test)]
#[path = "agent_activity_retention_tests.rs"]
mod retention_tests;

#[cfg(test)]
#[path = "agent_activity_rows_tests.rs"]
mod rows_tests;
