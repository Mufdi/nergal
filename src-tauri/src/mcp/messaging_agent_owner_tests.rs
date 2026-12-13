use super::*;
use crate::db::Database;
use crate::mcp::delivery::test_support::MockDelivery;
use crate::terminal::program_status::{ProgramStatus, ReportAction, RootState};
use std::sync::{Arc, Mutex};

fn enabled() -> crate::config::CrossSessionConfig {
    serde_json::from_str(r#"{"enabled":true}"#).unwrap()
}

#[test]
fn a_send_to_an_idle_target_with_no_recorded_owner_asks_the_delivery_whether_it_is_ready() {
    let mock = Arc::new(MockDelivery::new(false));
    mock.set_ready(false);
    let ctx = DaemonContext {
        ctl: crate::ctl::CtlRuntime::headless(),
        db: Arc::new(Mutex::new(Database::open_in_memory().unwrap())),
        agents: AgentRuntimeState::bootstrap().unwrap(),
        delivery: mock.clone(),
        worktree_gate: Default::default(),
    };
    ctx.agents.mark_live("qs-target", "pty-1");
    ctx.agents.apply_program_status(
        "qs-target",
        "pty-1",
        ReportAction::Set(ProgramStatus {
            state: RootState::Idle,
            kind: None,
            msg: None,
        }),
        1000,
    );
    ctx.agents
        .set_activity_for_test("qs-target", "idle", None, 1);

    let r = send_to_session(&ctx, &enabled(), "sender", "qs-target", "hello", None).unwrap();

    assert_eq!(r["delivery"], "queued");
    assert_eq!(mock.wake_calls(), 0);
    assert_eq!(
        mock.ready_checks(),
        1,
        "the send must decide like the drain (ready or schedule the poll), not stop at a missing owner"
    );
}
