// Seam (task 7.2): `send_to_session_with(ctx, cfg, sender, to, message, thread_id, enabled)` is
// `send_to_session` with the poll's `EnabledSource` injected instead of `live_enabled()`, which
// reads the user's real config. `send_to_session` calls it with `live_enabled()`.
use super::*;
use crate::db::Database;
use crate::mcp::delivery::test_support::MockDelivery;
use crate::terminal::program_status::{ProgramStatus, ReportAction, RootState};
use std::sync::{Arc, Mutex};

fn enabled_cfg() -> crate::config::CrossSessionConfig {
    serde_json::from_str(r#"{"enabled":true}"#).unwrap()
}

fn queued_send(target: &str, enabled: bool) -> Value {
    let mock = Arc::new(MockDelivery::new(false));
    mock.set_ready(false);
    let ctx = DaemonContext {
        ctl: crate::ctl::CtlRuntime::headless(),
        db: Arc::new(Mutex::new(Database::open_in_memory().unwrap())),
        agents: AgentRuntimeState::bootstrap().unwrap(),
        delivery: mock,
        worktree_gate: Default::default(),
    };
    ctx.agents.mark_live(target, "pty-1");
    ctx.agents.apply_program_status(
        target,
        "pty-1",
        ReportAction::Set(ProgramStatus {
            state: RootState::Idle,
            kind: None,
            msg: None,
        }),
        1000,
    );
    ctx.agents.set_activity_for_test(target, "idle", None, 1);
    send_to_session_with(
        &ctx,
        &enabled_cfg(),
        "sender",
        target,
        "hello",
        None,
        Arc::new(move || enabled),
    )
    .unwrap()
}

fn is_polling(target: &str) -> bool {
    polling_sessions().lock().unwrap().contains(target)
}

#[test]
fn a_queued_send_schedules_the_readiness_poll() {
    let r = queued_send("poll-target", true);

    assert_eq!(r["delivery"], "queued");
    assert!(is_polling("poll-target"));
}

#[test]
fn a_queued_send_with_the_kill_switch_off_schedules_no_poll() {
    let r = queued_send("poll-off-target", false);

    assert_eq!(r["delivery"], "queued");
    assert!(!is_polling("poll-off-target"));
}
