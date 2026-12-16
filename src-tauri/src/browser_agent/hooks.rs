use std::sync::Arc;

use serde_json::json;

use super::shared::{BrowserAgentShared, PopupClaim};
use crate::browser_webview::hooks::ChildHooks;
use crate::browser_webview::host::EventEmitter;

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
    fn on_new_window(&self, tab_id: &str, url: &str) -> bool {
        match self.shared.claim_popup(tab_id) {
            PopupClaim::NotAgent => return false,
            PopupClaim::Swallow => return true,
            PopupClaim::Accept => {}
        }
        let Some(session) = self.shared.session_of_tab(tab_id) else {
            return false;
        };
        self.emitter.emit_to(
            "main",
            "browser:agent-new-window",
            json!({"session": session, "from_tab": tab_id, "url": url}),
        );
        true
    }

    fn on_close_all(&self) {
        self.shared.clear_all();
    }
}
