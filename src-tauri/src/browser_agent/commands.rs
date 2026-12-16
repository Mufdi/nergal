use serde_json::{Value, json};

use super::access::Indicator;
use super::host::BrowserAgentHost;
use super::tabs::Mirror;

/// `browser_agent_access_set`: the toolbar toggle. Never asks, in either direction.
pub fn access_set(host: &dyn BrowserAgentHost, session: &str, enabled: bool) {
    host.set_on(session, enabled);
    host.emit_state(session);
}

/// `browser_agent_access_get`: `{enabled, state}`.
pub fn access_get(host: &dyn BrowserAgentHost, session: &str) -> Value {
    let access = host.access();
    let active = access.indicator(session, access.now()) == Indicator::Active;
    json!({
        "enabled": host.is_on(session),
        "state": if active { "active" } else { "idle" },
    })
}

/// `browser_agent_stop`: the pill, the chip and `leader k`.
pub fn stop(host: &dyn BrowserAgentHost, session: &str) {
    host.revoke(session);
}

/// `browser_agent_view_set`: the frontend's mirror of one session's tabs.
pub fn view_set(host: &dyn BrowserAgentHost, session: &str, mirror: Mirror) {
    host.shared().set_mirror(session, mirror);
}

/// `browser_agent_tab_opened`: the frontend reports the tab it opened for an agent popup.
pub fn tab_opened(
    host: &dyn BrowserAgentHost,
    session: &str,
    from_tab: &str,
    tab_id: &str,
    url: &str,
) {
    host.shared().tab_opened(session, from_tab, tab_id, url);
}

/// `browser_agent_session_closed`: the prune hook of a permanently closed session.
pub fn session_closed(host: &dyn BrowserAgentHost, session: &str) {
    host.revoke(session);
    host.shared().close_session(session);
}
