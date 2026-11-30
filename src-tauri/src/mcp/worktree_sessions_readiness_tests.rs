use super::*;
use crate::db::Database;
use crate::mcp::delivery::test_support::MockDelivery;
use crate::mcp::delivery::{SessionDelivery, is_in_flight};
use std::sync::{Arc, Mutex};

fn idle_requester(sid: &str) -> AgentRuntimeState {
    let agents = AgentRuntimeState::bootstrap().unwrap();
    agents.mark_live(sid, "pty-1");
    agents.record_activity(sid, "idle", None);
    agents
}

fn notify(gate: &WorktreeGateState, mock: &MockDelivery, agents: &AgentRuntimeState, sid: &str) {
    notify_outcome(
        gate,
        mock,
        agents,
        sid,
        "req-1",
        &WorktreeRequestState::Denied,
    );
}

#[test]
fn an_outcome_for_an_idle_requester_that_is_not_ready_for_a_paste_stays_pending() {
    let gate = WorktreeGateState::default();
    let mock = MockDelivery::new(false);
    mock.set_ready(false);
    let agents = idle_requester("wr-notify");

    notify(&gate, &mock, &agents, "wr-notify");

    assert_eq!(mock.wake_calls(), 0, "nothing may be pasted");
    assert_eq!(gate.take_outcomes("wr-notify").len(), 1);
}

#[test]
fn a_queued_outcome_is_withheld_by_the_stop_drain_until_the_target_is_ready() {
    let gate = WorktreeGateState::default();
    let mock = MockDelivery::new(false);
    mock.set_ready(false);
    gate.enqueue_outcome("wr-drain", "outcome note".to_string());

    drain_worktree_outcomes(&gate, &mock, "wr-drain");

    assert_eq!(mock.wake_calls(), 0, "not ready: nothing pasted");
    assert!(!is_in_flight("wr-drain"), "a withheld drain holds no mark");

    mock.set_ready(true);
    drain_worktree_outcomes(&gate, &mock, "wr-drain");

    assert_eq!(mock.wake_calls(), 1);
    mock.settle(true);
    assert!(gate.take_outcomes("wr-drain").is_empty());
}

#[tokio::test(start_paused = true)]
async fn the_ready_drain_keeps_an_outcome_pending_while_not_ready_and_delivers_it_once_ready() {
    let sid = "wr-ready-drain";
    let gate = Arc::new(WorktreeGateState::default());
    let mock = Arc::new(MockDelivery::new(false));
    mock.set_ready(false);
    let agents = idle_requester(sid);
    let db = Arc::new(Mutex::new(Database::open_in_memory().unwrap()));
    notify(&gate, &mock, &agents, sid);
    assert_eq!(mock.wake_calls(), 0, "not ready: the notify pastes nothing");

    crate::mcp::messaging::ready_drain(
        db.clone(),
        agents.clone(),
        Some(gate.clone()),
        mock.clone() as Arc<dyn SessionDelivery>,
        sid.to_string(),
        true,
    )
    .await;
    assert_eq!(mock.wake_calls(), 0, "not ready: nothing pasted");

    mock.set_ready(true);
    crate::mcp::messaging::ready_drain(
        db,
        agents,
        Some(gate.clone()),
        mock.clone() as Arc<dyn SessionDelivery>,
        sid.to_string(),
        true,
    )
    .await;

    assert_eq!(mock.wake_calls(), 1, "delivered after the target is ready");
    mock.settle(true);
    assert!(gate.take_outcomes(sid).is_empty());
}
