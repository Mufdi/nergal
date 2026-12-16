use serde_json::json;

use super::host::CtlHost;
use super::registry;
use crate::db::{ActivityEntry, SharedDb};

/// Inserts the row and emits `ctl:activity`; a DB error is logged and never fails the command.
pub fn record(db: &SharedDb, host: &dyn CtlHost, entry: ActivityEntry) -> Option<i64> {
    let inserted = match db.lock() {
        Ok(guard) => guard.insert_agent_activity(&entry),
        Err(poisoned) => Err(anyhow::anyhow!("database lock poisoned: {poisoned}")),
    };
    let id = match inserted {
        Ok(id) => id,
        Err(e) => {
            tracing::warn!("agent activity row not recorded: {e:#}");
            return None;
        }
    };
    let mut payload = json!(ActivityEntry { id, ..entry });
    payload["read_only"] = json!(registry::read_only(
        payload["command"].as_str().unwrap_or("")
    ));
    if payload["command"]
        .as_str()
        .is_some_and(|command| command.starts_with("browser_"))
    {
        payload["source"] = json!("browser");
    }
    host.emit("ctl:activity", payload);
    Some(id)
}

#[cfg(test)]
#[path = "activity_tests.rs"]
mod tests;
