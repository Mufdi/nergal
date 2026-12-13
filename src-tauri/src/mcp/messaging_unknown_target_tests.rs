use super::*;
use crate::db::Database;
use crate::mcp::delivery::NoopDelivery;
use std::sync::{Arc, Mutex};

#[test]
fn a_target_id_with_no_session_row_is_not_revivable() {
    let ctx = DaemonContext {
        ctl: crate::ctl::CtlRuntime::headless(),
        db: Arc::new(Mutex::new(Database::open_in_memory().unwrap())),
        agents: AgentRuntimeState::bootstrap().unwrap(),
        delivery: Arc::new(NoopDelivery),
        worktree_gate: Default::default(),
    };
    let cfg = crate::config::CrossSessionConfig {
        enabled: true,
        max_hops: 4,
        deadline_secs: 1800,
    };

    let r = send_to_session(&ctx, &cfg, "A", "ghost-id", "hola", None).unwrap();

    assert_eq!(r["status"], "inactive_target");
    assert_eq!(r["revivable"], false);
    let hint = r["hint"].as_str().unwrap().to_lowercase();
    assert!(hint.contains("does not exist"), "{hint}");
    assert!(!hint.contains("request_session_resume"), "{hint}");
}
