use super::*;

#[test]
fn the_continue_sentinel_never_arms_a_pending_rename() {
    assert!(!should_arm_rename_pending(
        true,
        Some("continue"),
        Some("continue"),
        true
    ));
}

#[test]
fn an_unresolved_resume_keeps_waiting_for_a_real_thread_id() {
    assert!(!should_arm_rename_pending(
        true,
        Some("continue"),
        Some("continue"),
        true
    ));
    assert!(should_arm_rename_pending(
        true,
        Some("continue"),
        Some("thread-1"),
        true
    ));
}
