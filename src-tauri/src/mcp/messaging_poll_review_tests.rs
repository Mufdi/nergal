use super::*;
use crate::agents::state::TurnOwner;
use crate::db::{CrossSessionMessage, CrossSessionThread, Database};
use crate::mcp::delivery::SessionDelivery;
use crate::mcp::delivery::test_support::MockDelivery;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

fn seed_pending(db: &SharedDb, to: &str) {
    let g = db.lock().unwrap();
    g.insert_cross_session_thread(&CrossSessionThread {
        id: format!("t-{to}"),
        originator_session: "from".into(),
        participants: vec!["from".into(), to.into()],
        status: "active".into(),
        max_hops: 4,
        msg_count: 1,
        summary: None,
        summarized_at: None,
        opened_at: None,
        deadline_at: Some(u64::MAX >> 1),
        created_at: 0,
    })
    .unwrap();
    g.insert_cross_session_message(&CrossSessionMessage {
        id: format!("m-{to}"),
        thread_id: format!("t-{to}"),
        from_session: "from".into(),
        to_session: to.into(),
        body: "hello".into(),
        depth: 1,
        dedup_key: format!("k-{to}"),
        agent_consumed_at: None,
        human_seen_at: None,
        created_at: 0,
    })
    .unwrap();
}

fn idle_live(sid: &str) -> AgentRuntimeState {
    let agents = AgentRuntimeState::bootstrap().unwrap();
    agents.mark_live(sid, "pty-1");
    agents.record_activity(sid, "idle", None);
    agents.record_turn_owner(sid, "pty-1", TurnOwner::Completed);
    agents
}

#[tokio::test(start_paused = true)]
async fn the_poll_re_reads_the_kill_switch_before_it_pastes() {
    let sid = "poll-kill-switch";
    let db: SharedDb = Arc::new(Mutex::new(Database::open_in_memory().unwrap()));
    seed_pending(&db, sid);
    let agents = idle_live(sid);
    let mock = Arc::new(MockDelivery::new(false));
    mock.set_ready(false);
    let switch = Arc::new(AtomicBool::new(true));
    let source_switch = Arc::clone(&switch);

    let poll = readiness_poll_source(
        db,
        agents,
        None,
        mock.clone() as Arc<dyn SessionDelivery>,
        sid.to_string(),
        Arc::new(move || source_switch.load(Ordering::SeqCst)),
        PollBackoff {
            first: Duration::from_secs(1),
            max: Duration::from_secs(4),
        },
    );
    let (pasted, ()) = tokio::join!(poll, async {
        tokio::time::sleep(Duration::from_millis(2500)).await;
        switch.store(false, Ordering::SeqCst);
        mock.set_ready(true);
    });

    assert_eq!(pasted, 0);
    assert_eq!(
        mock.wake_calls(),
        0,
        "cross-session was turned off mid-poll"
    );
}

#[tokio::test(start_paused = true)]
async fn the_poll_scheduled_by_a_ready_drain_carries_the_worktree_gate() {
    let sid = "poll-carries-gate";
    let db: SharedDb = Arc::new(Mutex::new(Database::open_in_memory().unwrap()));
    let agents = idle_live(sid);
    let gate = Arc::new(WorktreeGateState::default());
    let mock = Arc::new(MockDelivery::new(false));
    mock.set_ready(false);

    let pasted = ready_drain(
        db,
        agents,
        Some(gate.clone()),
        mock.clone() as Arc<dyn SessionDelivery>,
        sid.to_string(),
        true,
    )
    .await;
    assert_eq!(pasted, 0);

    gate.enqueue_outcome(sid, "outcome note".to_string());
    mock.set_ready(true);

    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    while mock.wake_calls() == 0 && std::time::Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(50));
    }
    assert_eq!(
        mock.wake_calls(),
        1,
        "the running poll must drain the outcome"
    );
    mock.settle(true);
}
