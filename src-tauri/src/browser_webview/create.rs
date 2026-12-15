use anyhow::Result;

use super::commands::BrowserEnv;
use super::host::{ChildEvents, CreateSpec, PageEvent};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CreateOutcome {
    Created,
    Closing,
    Superseded,
}

/// Fires from the layout module's engine signals; every method copies out of the
/// registry and releases its lock before calling a hook or the emitter.
pub struct ChildEventSink {
    env: BrowserEnv,
}

impl ChildEventSink {
    pub fn new(env: BrowserEnv) -> Self {
        Self { env }
    }
}

impl ChildEvents for ChildEventSink {
    fn on_commit(&self, _tab_id: &str) {}

    fn on_new_window(&self, _tab_id: &str, _url: &str) {}

    fn on_page_event(&self, _event: PageEvent) {}

    fn on_download(&self, _view_label: &str, _url: &str) {}
}

pub fn create_child(_env: &BrowserEnv, _spec: CreateSpec, _epoch: u64) -> Result<CreateOutcome> {
    anyhow::bail!("not implemented")
}

pub fn apply_current(_env: &BrowserEnv, _tab_id: &str) -> Result<()> {
    anyhow::bail!("not implemented")
}
