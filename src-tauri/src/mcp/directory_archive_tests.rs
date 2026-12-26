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
fn the_agent_directory_omits_archived_sessions() {
    let ctx = ctx();
    let now = now_secs();
    {
        let db = ctx.db.lock().unwrap();
        for (workspace, session) in [("w1", "s1"), ("w2", "s2")] {
            db.create_workspace(workspace, workspace, &format!("/repo/{workspace}"))
                .unwrap();
            db.create_session(&session_row(session, workspace, session))
                .unwrap();
            db.set_session_transcript(session, "/nonexistent.jsonl", now)
                .unwrap();
            db.set_session_summary(session, "sent the invoice", None, None, now)
                .unwrap();
        }
        db.set_workspace_archived("w1", true).unwrap();
    }

    let listed: Vec<String> = list_sessions(&ctx, None)
        .unwrap()
        .into_iter()
        .map(|d| d.session_id)
        .collect();
    let read = get_session(&ctx, "s1").unwrap();
    let found = crate::mcp::messaging::search_sessions(&ctx, "invoice").unwrap();

    assert_eq!(listed, ["s2"]);
    assert!(read.is_none(), "reading s1 finds no session");
    let found: Vec<&str> = found["results"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["session_id"].as_str().unwrap())
        .collect();
    assert_eq!(found, ["s2"]);
}
