use serde_json::{Value, json};

use super::host::BrowserAgentHost;
use super::tabs::Mirror;

/// `browser_agent_access_set`: the toolbar toggle. Never asks, in either direction.
pub fn access_set(_host: &dyn BrowserAgentHost, _session: &str, _enabled: bool) {}

/// `browser_agent_access_get`: `{enabled, state}`.
pub fn access_get(_host: &dyn BrowserAgentHost, _session: &str) -> Value {
    json!({})
}

/// `browser_agent_stop`: the pill, the chip and `leader k`.
pub fn stop(_host: &dyn BrowserAgentHost, _session: &str) {}

/// `browser_agent_view_set`: the frontend's mirror of one session's tabs.
pub fn view_set(_host: &dyn BrowserAgentHost, _session: &str, _mirror: Mirror) {}

/// `browser_agent_tab_opened`: the frontend reports the tab it opened for an agent popup.
pub fn tab_opened(
    _host: &dyn BrowserAgentHost,
    _session: &str,
    _from_tab: &str,
    _tab_id: &str,
    _url: &str,
) {
}

/// `browser_agent_session_closed`: the prune hook of a permanently closed session.
pub fn session_closed(_host: &dyn BrowserAgentHost, _session: &str) {}
