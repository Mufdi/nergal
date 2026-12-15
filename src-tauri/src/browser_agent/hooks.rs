use std::sync::Arc;

use super::shared::BrowserAgentShared;
use crate::browser_webview::hooks::ChildHooks;
use crate::browser_webview::host::EventEmitter;

#[allow(dead_code)]
pub struct BrowserAgentHooks {
    shared: Arc<BrowserAgentShared>,
    emitter: Arc<dyn EventEmitter>,
}

impl BrowserAgentHooks {
    pub fn new(shared: Arc<BrowserAgentShared>, emitter: Arc<dyn EventEmitter>) -> Self {
        Self { shared, emitter }
    }
}

impl ChildHooks for BrowserAgentHooks {
    fn on_new_window(&self, _tab_id: &str, _url: &str) -> bool {
        false
    }

    fn on_close_all(&self) {}
}
