use std::time::Instant;

use super::access::TickReport;
use super::host::BrowserAgentHost;

/// Called by the runner right after `access.begin`: registers the OS stop chord for the first
/// active session.
pub fn on_action_start(_host: &dyn BrowserAgentHost, _now: Instant) {}

/// The idle timer: reports sessions that went idle, releases leases that aged out and drops the
/// OS stop chord when no session is active any more.
pub fn apply_tick(_host: &dyn BrowserAgentHost, _now: Instant) -> TickReport {
    TickReport::default()
}

/// The OS chord handler: revokes every session whose indicator is active.
pub fn stop_all_active(_host: &dyn BrowserAgentHost, _now: Instant) -> Vec<String> {
    Vec::new()
}
