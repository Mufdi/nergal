//! Thread summary runner (FRI-658 group 3).

use std::sync::Arc;

use anyhow::Result;
use async_trait::async_trait;
use serde_json::Value;

use crate::config::SummaryBackend;
use crate::db::SharedDb;

#[allow(dead_code)]
pub const THREAD_INSTRUCTION: &str = "";

#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThreadSummaryOutcome {
    Stored,
    Skipped,
    Failed,
}

#[allow(dead_code)]
#[async_trait]
pub trait ThreadSummaryEnv: Send + Sync {
    fn feature_enabled(&self) -> bool;
    fn summary_backend(&self, session_id: &str) -> Option<SummaryBackend>;
    fn session_name(&self, session_id: &str) -> Option<String>;
    async fn summarize(&self, instruction: &str, text: &str) -> Result<String>;
    fn emit(&self, event: &str, payload: Value);
}

#[allow(dead_code)]
pub async fn run_thread_summary(
    _db: &SharedDb,
    _env: &dyn ThreadSummaryEnv,
    _thread_id: &str,
    _upto: u64,
) -> ThreadSummaryOutcome {
    ThreadSummaryOutcome::Skipped
}

#[allow(dead_code)]
pub fn spawn_thread_summary(
    _db: SharedDb,
    _env: Arc<dyn ThreadSummaryEnv>,
    _thread_id: &str,
    _upto: u64,
) {
}

#[cfg(test)]
#[path = "thread_tests.rs"]
mod thread_tests;
