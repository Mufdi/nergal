use super::host::CtlHost;
use crate::db::{ActivityEntry, SharedDb};

/// Inserts the row and emits `ctl:activity`; a DB error is logged and never fails the command.
pub fn record(_db: &SharedDb, _host: &dyn CtlHost, _entry: ActivityEntry) -> Option<i64> {
    unimplemented!("agent-control-foundation 4.4: insert row, emit ctl:activity with read_only")
}

#[cfg(test)]
#[path = "activity_tests.rs"]
mod tests;
