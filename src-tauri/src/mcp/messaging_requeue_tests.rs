use super::*;
use crate::db::{CrossSessionMessage, Database};
use crate::mcp::delivery::test_support::MockDelivery;
use std::sync::{Arc, Mutex};

fn ctx_with_pending() -> DaemonContext {
    let ctx = DaemonContext {
        ctl: crate::ctl::CtlRuntime::headless(),
        db: Arc::new(Mutex::new(Database::open_in_memory().unwrap())),
        agents: AgentRuntimeState::bootstrap().unwrap(),
        delivery: Arc::new(MockDelivery::new(false)),
        worktree_gate: Default::default(),
    };
    ctx.agents.mark_live("rq-target", "pty-1");
    ctx.with_db(|db| {
        db.conn().execute(
            "INSERT INTO cross_session_threads
               (id, originator_session, participants, status, max_hops, msg_count, deadline_at, created_at)
             VALUES ('t1', 'sender', '[\"sender\",\"rq-target\"]', 'active', 4, 1, 4000000000, 0)",
            [],
        )?;
        db.insert_cross_session_message(&CrossSessionMessage {
            id: "m1".into(),
            thread_id: "t1".into(),
            from_session: "sender".into(),
            to_session: "rq-target".into(),
            body: "hello".into(),
            depth: 1,
            dedup_key: "k-m1".into(),
            agent_consumed_at: None,
            human_seen_at: None,
            created_at: 1,
        })
    })
    .unwrap();
    ctx
}

#[test]
fn a_message_read_before_any_owner_is_recorded_is_released_when_the_pty_ends() {
    let ctx = ctx_with_pending();

    read_messages(&ctx, "rq-target", None).unwrap();
    let released = ctx
        .agents
        .mark_dead_if_notes("rq-target", "pty-1")
        .unwrap_or_default();

    assert_eq!(released, vec!["m1".to_string()]);
}

#[test]
fn a_message_read_by_the_current_owner_is_released_when_that_owner_is_replaced() {
    use crate::agents::state::{OwnerIdentity, TurnOwner};
    let ctx = ctx_with_pending();
    ctx.agents
        .record_turn_owner("rq-target", "pty-1", TurnOwner::Group(801));
    ctx.agents.record_owner_identity(
        "rq-target",
        "pty-1",
        OwnerIdentity {
            leader_start: Some(5),
            agent_pids: vec![801],
        },
    );

    read_messages(&ctx, "rq-target", None).unwrap();
    let mut released = ctx
        .agents
        .record_turn_owner("rq-target", "pty-1", TurnOwner::Group(960));
    released.extend(ctx.agents.record_owner_identity(
        "rq-target",
        "pty-1",
        OwnerIdentity {
            leader_start: Some(9),
            agent_pids: vec![960],
        },
    ));

    assert_eq!(released, vec!["m1".to_string()]);
}
