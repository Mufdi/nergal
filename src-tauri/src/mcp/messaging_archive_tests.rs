use std::sync::{Arc, Mutex};

use super::*;
use crate::agents::state::AgentRuntimeState;
use crate::ctl::fake_host::session_row;
use crate::db::Database;
use crate::mcp::DaemonContext;

fn ctx() -> DaemonContext {
    DaemonContext {
        ctl: crate::ctl::CtlRuntime::headless(),
        db: Arc::new(Mutex::new(Database::open_in_memory().unwrap())),
        agents: AgentRuntimeState::bootstrap().unwrap(),
        delivery: Arc::new(crate::mcp::delivery::NoopDelivery),
        worktree_gate: Default::default(),
    }
}

#[test]
fn a_message_to_an_archived_session_is_refused() {
    let ctx = ctx();
    {
        let db = ctx.db.lock().unwrap();
        db.create_workspace("w1", "w1", "/repo/w1").unwrap();
        for id in ["s1", "s1-archive-live"] {
            db.create_session(&session_row(id, "w1", id)).unwrap();
        }
        db.set_workspace_archived("w1", true).unwrap();
    }
    // A terminal that outlived the archive must not make its session reachable.
    ctx.agents.mark_live("s1-archive-live", "pty-archive-live");
    let cfg = crate::config::CrossSessionConfig {
        enabled: true,
        max_hops: 4,
        deadline_secs: 1800,
    };
    let send = |to: &str| send_to_session(&ctx, &cfg, "sender", to, "hello", None).unwrap();

    let unknown = send("nope");
    let answer = send("s1");

    assert_eq!(answer["status"], "inactive_target");
    assert_eq!(answer["revivable"], false);
    assert_eq!(answer, unknown);
    assert_eq!(send("s1-archive-live"), unknown);
    let stored: i64 = ctx
        .db
        .lock()
        .unwrap()
        .conn()
        .query_row("SELECT COUNT(*) FROM cross_session_messages", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(stored, 0);
}
