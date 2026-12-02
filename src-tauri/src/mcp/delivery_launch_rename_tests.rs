use super::test_support::MockDelivery;
use super::*;
use crate::agents::state::AgentRuntimeState;
use crate::models::{Session, SessionStatus};
use std::sync::Arc;

fn agents() -> AgentRuntimeState {
    AgentRuntimeState::bootstrap().unwrap()
}

fn db_with_session(sid: &str, name: &str) -> SharedDb {
    let db = crate::db::Database::open_in_memory().unwrap();
    db.create_workspace("ws1", "ws", "repo").unwrap();
    db.create_session(&Session {
        id: sid.to_string(),
        name: name.to_string(),
        workspace_id: "ws1".into(),
        worktree_path: None,
        worktree_branch: None,
        merge_target: None,
        status: SessionStatus::Idle,
        created_at: 0,
        updated_at: 0,
        agent_id: "codex".into(),
        agent_internal_session_id: None,
        agent_capabilities: Vec::new(),
        worktree_pending_delete: false,
        pinned_note_paths: Vec::new(),
        launch_options: None,
        env_shells: Vec::new(),
        active_clickup_task_id: None,
        pinned_clickup_task_ids: Vec::new(),
        active_linear_issue_id: None,
        pinned_linear_issue_ids: Vec::new(),
    })
    .unwrap();
    Arc::new(std::sync::Mutex::new(db))
}

fn armed_after_first_stop(agents: &AgentRuntimeState, sid: &str, pty: &str) {
    agents.mark_live(sid, pty);
    agents.arm_launch_rename(sid, pty);
    agents.note_launch_stop(sid);
}

fn is_armed(agents: &AgentRuntimeState, sid: &str) -> bool {
    agents.launch_renames.contains_key(sid)
}

#[test]
fn a_ready_clean_completed_launch_pastes_the_rename_text_once() {
    let (db, agents, mock) = (
        db_with_session("lr-paste", "fix login"),
        agents(),
        MockDelivery::new(false),
    );
    armed_after_first_stop(&agents, "lr-paste", "pty-1");

    let first = drain_launch_rename(&db, &mock, &agents, "lr-paste");
    let second = drain_launch_rename(&db, &mock, &agents, "lr-paste");

    assert_eq!(first, 1);
    assert_eq!(mock.wake_calls(), 1);
    assert_eq!(mock.last_note(), Some("/rename fix login".to_string()));
    assert_eq!(second, 0, "the un-settled paste holds the marker");
    assert_eq!(mock.wake_calls(), 1);
    mock.settle(true);
}

#[test]
fn a_confirmed_submit_disarms_the_entry_and_frees_the_marker() {
    let (db, agents, mock) = (
        db_with_session("lr-confirmed", "fix login"),
        agents(),
        MockDelivery::new(false),
    );
    armed_after_first_stop(&agents, "lr-confirmed", "pty-1");
    assert_eq!(drain_launch_rename(&db, &mock, &agents, "lr-confirmed"), 1);

    mock.settle(true);

    assert!(!is_armed(&agents, "lr-confirmed"));
    assert!(!is_in_flight("lr-confirmed"));
}

#[test]
fn a_failed_submit_frees_the_marker_and_the_next_drain_pastes_again() {
    let (db, agents, mock) = (
        db_with_session("lr-failed", "fix login"),
        agents(),
        MockDelivery::new(false),
    );
    armed_after_first_stop(&agents, "lr-failed", "pty-1");
    assert_eq!(drain_launch_rename(&db, &mock, &agents, "lr-failed"), 1);

    mock.settle(false);

    assert!(is_armed(&agents, "lr-failed"));
    assert!(!is_in_flight("lr-failed"));
    assert_eq!(drain_launch_rename(&db, &mock, &agents, "lr-failed"), 1);
    assert_eq!(mock.wake_calls(), 2);
    mock.settle(true);
}

#[test]
fn no_rename_is_pasted_before_the_first_stop_of_the_launch() {
    let (db, agents, mock) = (
        db_with_session("lr-nostop", "fix login"),
        agents(),
        MockDelivery::new(false),
    );
    agents.mark_live("lr-nostop", "pty-1");
    agents.arm_launch_rename("lr-nostop", "pty-1");

    assert_eq!(drain_launch_rename(&db, &mock, &agents, "lr-nostop"), 0);

    assert_eq!(mock.wake_calls(), 0);
    assert!(is_armed(&agents, "lr-nostop"));
}

#[test]
fn a_relaunched_pty_never_receives_the_rename_of_the_previous_one() {
    let (db, agents, mock) = (
        db_with_session("lr-stale", "fix login"),
        agents(),
        MockDelivery::new(false),
    );
    armed_after_first_stop(&agents, "lr-stale", "pty-1");
    agents.mark_live("lr-stale", "pty-2");

    assert_eq!(drain_launch_rename(&db, &mock, &agents, "lr-stale"), 0);

    assert_eq!(mock.wake_calls(), 0);
    assert!(is_armed(&agents, "lr-stale"));
}

#[test]
fn a_session_that_is_not_ready_gets_no_rename_and_stays_armed() {
    let (db, agents, mock) = (
        db_with_session("lr-notready", "fix login"),
        agents(),
        MockDelivery::new(false),
    );
    armed_after_first_stop(&agents, "lr-notready", "pty-1");
    mock.set_ready(false);

    assert_eq!(drain_launch_rename(&db, &mock, &agents, "lr-notready"), 0);

    assert_eq!(mock.wake_calls(), 0);
    assert!(is_armed(&agents, "lr-notready"));
}

#[test]
fn a_dirty_draft_gets_no_rename_and_stays_armed() {
    let (db, agents, mock) = (
        db_with_session("lr-dirty", "fix login"),
        agents(),
        MockDelivery::new(false),
    );
    armed_after_first_stop(&agents, "lr-dirty", "pty-1");
    mock.set_draft_clean(false);

    assert_eq!(drain_launch_rename(&db, &mock, &agents, "lr-dirty"), 0);

    assert_eq!(mock.wake_calls(), 0);
    assert!(is_armed(&agents, "lr-dirty"));
}

#[test]
fn another_wake_holding_the_marker_blocks_the_rename_and_leaves_it_armed() {
    let (db, agents, mock) = (
        db_with_session("lr-marker", "fix login"),
        agents(),
        MockDelivery::new(false),
    );
    armed_after_first_stop(&agents, "lr-marker", "pty-1");
    assert!(try_mark_in_flight("lr-marker"));

    let drained = drain_launch_rename(&db, &mock, &agents, "lr-marker");
    clear_in_flight("lr-marker");

    assert_eq!(drained, 0);
    assert_eq!(mock.wake_calls(), 0);
    assert!(is_armed(&agents, "lr-marker"));
}

#[test]
fn a_session_without_an_entry_is_not_even_probed_for_readiness() {
    let (db, agents, mock) = (
        db_with_session("lr-none", "fix login"),
        agents(),
        MockDelivery::new(false),
    );
    agents.mark_live("lr-none", "pty-1");

    assert_eq!(drain_launch_rename(&db, &mock, &agents, "lr-none"), 0);

    assert_eq!(mock.ready_checks(), 0);
}

#[test]
fn an_empty_name_disarms_the_entry_and_frees_the_marker() {
    let (db, agents, mock) = (
        db_with_session("lr-empty", " "),
        agents(),
        MockDelivery::new(false),
    );
    armed_after_first_stop(&agents, "lr-empty", "pty-1");

    assert_eq!(drain_launch_rename(&db, &mock, &agents, "lr-empty"), 0);

    assert_eq!(mock.wake_calls(), 0);
    assert!(!is_armed(&agents, "lr-empty"));
    assert!(!is_in_flight("lr-empty"));
}

#[test]
fn a_paste_error_frees_the_marker_and_leaves_the_entry_armed() {
    let (db, agents, mock) = (
        db_with_session("lr-pasteerr", "fix login"),
        agents(),
        MockDelivery::new(true),
    );
    armed_after_first_stop(&agents, "lr-pasteerr", "pty-1");

    assert_eq!(drain_launch_rename(&db, &mock, &agents, "lr-pasteerr"), 0);

    assert_eq!(mock.wake_calls(), 1);
    assert!(!is_in_flight("lr-pasteerr"));
    assert!(is_armed(&agents, "lr-pasteerr"));
}

#[test]
fn arming_again_with_a_new_pty_replaces_the_entry_until_its_own_stop() {
    let agents = agents();
    armed_after_first_stop(&agents, "lr-rearm", "pty-1");
    assert!(agents.launch_rename_eligible("lr-rearm"));

    agents.mark_live("lr-rearm", "pty-2");
    agents.arm_launch_rename("lr-rearm", "pty-2");

    assert!(!agents.launch_rename_eligible("lr-rearm"));
    agents.note_launch_stop("lr-rearm");
    assert!(agents.launch_rename_eligible("lr-rearm"));
}

#[test]
fn deliver_rename_pastes_the_slash_command_with_no_raw_carriage_return() {
    let (db, agents, mock) = (
        db_with_session("lr-deliver", "new name"),
        agents(),
        MockDelivery::new(false),
    );

    let delivered = deliver_rename(&db, &mock, &agents, "lr-deliver");

    assert!(delivered);
    assert_eq!(mock.wake_calls(), 1);
    assert_eq!(mock.last_note(), Some("/rename new name".to_string()));
    mock.settle(true);
}

#[test]
fn deliver_rename_pastes_nothing_when_a_guard_fails() {
    let agents = agents();
    for (case, sid) in [
        ("draft dirty", "lr-deliver-dirty"),
        ("not ready", "lr-deliver-notready"),
        ("marker held", "lr-deliver-marker"),
    ] {
        let (db, mock) = (db_with_session(sid, "new name"), MockDelivery::new(false));
        match case {
            "draft dirty" => mock.set_draft_clean(false),
            "not ready" => mock.set_ready(false),
            _ => assert!(try_mark_in_flight(sid)),
        }

        let delivered = deliver_rename(&db, &mock, &agents, sid);
        clear_in_flight(sid);

        assert!(!delivered, "{case}");
        assert_eq!(mock.wake_calls(), 0, "{case}");
    }
}
