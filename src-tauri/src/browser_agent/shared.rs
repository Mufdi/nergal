use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::access::{BrowserAgentAccess, Clock};
use super::tabs::{AgentTabs, Mirror};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenedTab {
    pub tab_id: String,
    pub url: String,
}

/// Everything the tools and the hooks share that needs no webview: the permission, the tab mirrors,
/// the agent's own tabs, popups and the per-session action lock.
pub struct BrowserAgentShared {
    pub access: BrowserAgentAccess,
}

impl Default for BrowserAgentShared {
    fn default() -> Self {
        Self::new()
    }
}

impl BrowserAgentShared {
    pub fn new() -> Self {
        Self {
            access: BrowserAgentAccess::new(),
        }
    }

    pub fn with_clock(clock: Arc<dyn Clock>) -> Self {
        Self {
            access: BrowserAgentAccess::with_clock(clock),
        }
    }

    pub fn set_mirror(&self, _session: &str, _mirror: Mirror) {}

    pub fn mirror(&self, _session: &str) -> Mirror {
        Mirror::default()
    }

    pub fn agent_tabs(&self, _session: &str) -> AgentTabs {
        AgentTabs::default()
    }

    pub fn set_target(&self, _session: &str, _tab: &str, _opened_by_agent: bool) {}

    pub fn forget_tab(&self, _session: &str, _tab: &str) {}

    pub fn session_of_tab(&self, _tab: &str) -> Option<String> {
        None
    }

    /// True when the agent is acting on `tab`, so the popup is the agent's and not the user's.
    pub fn note_new_window(&self, _tab: &str, _url: &str) -> bool {
        false
    }

    pub fn tab_opened(&self, _session: &str, _from_tab: &str, _tab_id: &str, _url: &str) {}

    pub async fn wait_opened_tab(
        &self,
        _session: &str,
        _from_tab: &str,
        _timeout: Duration,
    ) -> Option<OpenedTab> {
        None
    }

    pub fn pin(&self, _tab: &str) {}

    pub fn pinned(&self) -> Vec<String> {
        vec![String::new()]
    }

    pub fn clear_all(&self) {}

    pub fn session_lock(&self, _session: &str) -> Arc<tokio::sync::Mutex<()>> {
        Arc::new(tokio::sync::Mutex::new(()))
    }

    pub fn close_session(&self, _session: &str) {}
}

/// The `browser:agent-state` payload: `{session_id, enabled, state}`.
pub fn state_payload(_shared: &BrowserAgentShared, _session: &str, _now: Instant) -> Value {
    json!(null)
}
