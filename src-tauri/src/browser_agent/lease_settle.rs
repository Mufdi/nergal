use super::access::BrowserAgentAccess;

pub(crate) fn is_current(access: &BrowserAgentAccess, session: &str, generation: u64) -> bool {
    access
        .admit(session)
        .is_some_and(|admission| admission.generation == generation)
}

/// A Stop that lands while the host builds a view revokes before the blocking thread takes its
/// lease, so the lease would never reach `StopReport`. Registering it with the access book is
/// what lets Stop and the tick find it; when the generation is gone it is given back at once,
/// but only when this call added it: a newer call may hold the same tab.
pub(crate) fn hold_while_current(
    access: &BrowserAgentAccess,
    session: &str,
    tab: &str,
    generation: u64,
    hold: impl FnOnce() -> bool,
    release: impl FnOnce(),
) -> bool {
    let added = hold();
    if access.confirm_lease(session, tab, generation) {
        return true;
    }
    if added {
        release();
    }
    false
}
