use serde_json::{Value, json};

use super::access::Indicator;
use super::host::BrowserAgentHost;
use super::stop::release_holds;
use super::tabs::Mirror;

/// `browser_agent_access_set`: the toolbar toggle. Never asks, in either direction.
pub fn access_set(host: &dyn BrowserAgentHost, session: &str, enabled: bool) {
    if !enabled {
        release_holds(host, session);
    }
    host.set_on(session, enabled);
    host.emit_state(session);
}

/// `browser.access-set enabled=true`: grants only when the permission is already on or the user
/// confirmed, checked and set under one lock. Returns whether the permission is on afterwards.
pub fn access_grant(host: &dyn BrowserAgentHost, session: &str, confirmed: bool) -> bool {
    let granted = host.access().grant_if(session, confirmed);
    if granted {
        host.emit_state(session);
    }
    granted
}

/// `browser_agent_access_get`: `{enabled, state}`.
pub fn access_get(host: &dyn BrowserAgentHost, session: &str) -> Value {
    let access = host.access();
    let active = access.indicator(session, access.now()) == Indicator::Active;
    let mut state = json!({
        "enabled": host.is_on(session),
        "state": if active { "active" } else { "idle" },
    });
    if let Some(dialog) = host.shared().held_dialog_of(session) {
        state["dialog"] = dialog.brief();
    }
    state
}

/// `browser_agent_stop`: the pill, the chip and `leader k`.
pub fn stop(host: &dyn BrowserAgentHost, session: &str) {
    release_holds(host, session);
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
    release_holds(host, session);
    host.revoke(session);
    host.clear_upload_copies(session);
    host.shared().close_session(session);
}

/// The permission belongs to the agent process the user granted it to, so it ends with that
/// process: a resumed or relaunched agent has to be granted again.
pub fn agent_exited(host: &dyn BrowserAgentHost, session: &str) {
    if host.is_on(session) {
        stop(host, session);
    }
}
