use super::*;

#[test]
fn a_resume_of_a_codex_session_with_a_pending_rename_arms_it() {
    assert!(should_arm_rename_pending(
        true,
        Some("continue"),
        Some("thread-1"),
        true
    ));
}

#[test]
fn a_resume_by_id_of_a_codex_session_with_a_pending_rename_arms_it() {
    assert!(should_arm_rename_pending(
        true,
        Some("thread-1"),
        Some("thread-1"),
        true
    ));
}

#[test]
fn a_resume_without_a_pending_rename_stays_unarmed() {
    assert!(!should_arm_rename_pending(
        true,
        Some("continue"),
        Some("thread-1"),
        false
    ));
}

#[test]
fn a_resume_that_fell_back_to_a_fresh_launch_stays_unarmed_even_when_pending() {
    assert!(!should_arm_rename_pending(
        true,
        Some("continue"),
        None,
        true
    ));
}

#[test]
fn a_fresh_codex_launch_still_arms_whatever_the_flag() {
    assert!(should_arm_rename_pending(true, None, None, false));
    assert!(should_arm_rename_pending(true, None, None, true));
}

#[test]
fn a_session_of_another_agent_never_arms() {
    assert!(!should_arm_rename_pending(
        false,
        Some("conv-1"),
        Some("conv-1"),
        true
    ));
    assert!(!should_arm_rename_pending(false, None, None, true));
}
