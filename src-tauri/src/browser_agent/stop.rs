use std::time::Instant;

use super::access::TickReport;
use super::host::BrowserAgentHost;

/// Called by the runner right after `access.begin`: registers the OS stop chord for the first
/// active session.
pub fn on_action_start(host: &dyn BrowserAgentHost, now: Instant) {
    let shared = host.shared();
    if shared.access.active_sessions(now).is_empty() {
        return;
    }
    if shared.claim_chord() {
        host.chord_register();
    }
}

/// The idle timer: reports sessions that went idle, releases leases that aged out and drops the
/// OS stop chord when no session is active any more.
pub fn apply_tick(host: &dyn BrowserAgentHost, now: Instant) -> TickReport {
    let shared = host.shared();
    let report = shared.access.tick(now);
    for (session, tab) in &report.release {
        host.release_lease(session, tab);
    }
    for session in &report.idle {
        host.emit_state(session);
    }
    if shared.access.active_sessions(now).is_empty() && shared.release_chord() {
        host.chord_unregister();
    }
    report
}

/// The OS chord handler: revokes every session whose indicator is active.
pub fn stop_all_active(host: &dyn BrowserAgentHost, now: Instant) -> Vec<String> {
    let active = host.shared().access.active_sessions(now);
    for session in &active {
        host.revoke(session);
    }
    active
}
