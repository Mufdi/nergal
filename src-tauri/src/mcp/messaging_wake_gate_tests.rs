use super::*;
use crate::agents::state::TurnOwner;
use crate::db::{CrossSessionMessage, CrossSessionThread, Database};
use crate::mcp::delivery::SessionDelivery;
use crate::mcp::delivery::test_support::MockDelivery;
use crate::terminal::program_status::{ProgramStatus, ReportAction, RootState};
use std::sync::{Arc, Mutex};
use std::time::Duration;

fn ctx_with(mock: &Arc<MockDelivery>) -> DaemonContext {
    DaemonContext {
        ctl: crate::ctl::CtlRuntime::headless(),
        db: Arc::new(Mutex::new(Database::open_in_memory().unwrap())),
        agents: AgentRuntimeState::bootstrap().unwrap(),
        delivery: mock.clone(),
        worktree_gate: Default::default(),
    }
}

fn enabled() -> crate::config::CrossSessionConfig {
    crate::config::CrossSessionConfig {
        enabled: true,
        max_hops: 4,
        deadline_secs: 1800,
    }
}

fn set_root(agents: &AgentRuntimeState, sid: &str, state: RootState) {
    agents.apply_program_status(
        sid,
        "pty-1",
        ReportAction::Set(ProgramStatus {
            state,
            kind: None,
            msg: None,
        }),
        1000,
    );
}

fn pending_for(ctx: &DaemonContext, sid: &str) -> usize {
    ctx.with_db(|db| db.cross_session_undelivered_for(sid))
        .unwrap()
        .len()
}

// -- send_to_session: readiness decides, not a completed turn --

#[test]
fn a_fresh_target_that_is_not_ready_gets_queued_and_nothing_is_pasted() {
    let cases: [(&str, &str, Option<RootState>); 2] = [
        (
            "fresh-codex",
            "codex-like: no root status, no hook activity",
            None,
        ),
        (
            "fresh-cc",
            "claude-code-like: root status idle at startup",
            Some(RootState::Idle),
        ),
    ];
    for (sid, name, root) in cases {
        let mock = Arc::new(MockDelivery::new(false));
        mock.set_ready(false);
        let ctx = ctx_with(&mock);
        ctx.agents.mark_live(sid, "pty-1");
        if let Some(root) = root {
            set_root(&ctx.agents, sid, root);
            ctx.agents
                .set_activity_for_test(sid, "idle", None, now_secs().saturating_sub(60));
        }

        let r = send_to_session(&ctx, &enabled(), "sender", sid, "hello", None).unwrap();

        assert_eq!(r["delivery"], "queued", "{name}");
        assert!(mock.ready_checks() >= 1, "{name}: readiness was consulted");
        assert_eq!(mock.wake_calls(), 0, "{name}: nothing may be pasted");
        assert_eq!(pending_for(&ctx, sid), 1, "{name}: the message waits");
    }
}

#[test]
fn a_ready_target_with_no_completed_turn_gets_the_wake_pasted() {
    let mock = Arc::new(MockDelivery::new(false));
    let ctx = ctx_with(&mock);
    ctx.agents.mark_live("fresh-ready", "pty-1");

    let r = send_to_session(&ctx, &enabled(), "sender", "fresh-ready", "hello", None).unwrap();

    assert_eq!(r["delivery"], "delivered");
    assert_eq!(mock.pastes(), 1);
    mock.settle(true);
}

#[test]
fn a_target_that_completed_a_turn_gets_the_wake_pasted_and_reports_delivered() {
    let mock = Arc::new(MockDelivery::new(false));
    let ctx = ctx_with(&mock);
    ctx.agents.mark_live("owned", "pty-1");
    ctx.agents
        .record_turn_owner("owned", "pty-1", TurnOwner::Group(4242));

    let r = send_to_session(&ctx, &enabled(), "sender", "owned", "hello", None).unwrap();

    assert_eq!(r["delivery"], "delivered");
    assert_eq!(mock.pastes(), 1);
    mock.settle(true);
}

// -- readiness poll (paused tokio clock) --

const FIRST: Duration = Duration::from_secs(1);
const MAX: Duration = Duration::from_secs(4);
const BOUND: Duration = Duration::from_secs(120);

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

struct PollFixture {
    db: SharedDb,
    agents: AgentRuntimeState,
    mock: Arc<MockDelivery>,
}

impl PollFixture {
    fn new(sid: &str) -> Self {
        let agents = AgentRuntimeState::bootstrap().unwrap();
        agents.mark_live(sid, "pty-1");
        set_root(&agents, sid, RootState::Idle);
        Self {
            db: Arc::new(Mutex::new(Database::open_in_memory().unwrap())),
            agents,
            mock: Arc::new(MockDelivery::new(false)),
        }
    }

    async fn poll(&self, sid: &str) -> usize {
        tokio::time::timeout(
            BOUND,
            readiness_poll(
                self.db.clone(),
                self.agents.clone(),
                self.mock.clone() as Arc<dyn SessionDelivery>,
                sid.to_string(),
                true,
                FIRST,
                MAX,
            ),
        )
        .await
        .expect("the poll never stopped")
    }
}

#[tokio::test(start_paused = true)]
async fn a_withheld_wake_is_pasted_once_when_the_delivery_reports_ready() {
    let fx = PollFixture::new("rp-ready");
    seed_pending(&fx.db, "rp-ready");
    fx.mock.set_ready(false);

    let (pasted, ()) = tokio::join!(fx.poll("rp-ready"), async {
        tokio::time::sleep(Duration::from_millis(3500)).await;
        assert_eq!(fx.mock.pastes(), 0, "nothing is pasted while not ready");
        assert!(fx.mock.ready_checks() >= 2, "the poll keeps re-checking");
        fx.mock.set_ready(true);
    });

    assert_eq!(pasted, 1);
    assert_eq!(fx.mock.pastes(), 1);
    fx.mock.settle(true);
}

#[tokio::test(start_paused = true)]
async fn the_poll_stops_without_pasting_when_the_session_cannot_take_a_wake() {
    struct Case {
        name: &'static str,
        live: bool,
        idle: bool,
        queued: bool,
    }
    let cases = [
        Case {
            name: "not live",
            live: false,
            idle: true,
            queued: true,
        },
        Case {
            name: "not idle",
            live: true,
            idle: false,
            queued: true,
        },
        Case {
            name: "nothing queued",
            live: true,
            idle: true,
            queued: false,
        },
    ];
    for case in cases {
        let sid = format!("rp-stop-{}", case.name.replace(' ', "-"));
        let fx = PollFixture::new(&sid);
        if !case.idle {
            set_root(&fx.agents, &sid, RootState::Working);
            fx.agents.record_activity(&sid, "running", None);
        }
        if case.queued {
            seed_pending(&fx.db, &sid);
        }
        if !case.live {
            fx.agents.mark_dead(&sid);
        }

        let pasted = fx.poll(&sid).await;

        assert_eq!(pasted, 0, "{}", case.name);
        assert_eq!(fx.mock.wake_calls(), 0, "{}", case.name);
    }
}
