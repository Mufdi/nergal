use super::*;
use crate::agents::state::TurnOwner;
use crate::db::Database;
use crate::mcp::delivery::NoopDelivery;
use crate::models::{Session, SessionStatus};
use std::sync::{Arc, Mutex};

const U1: &str = "0199a1b2-0000-7000-8000-000000000001";
const FALLBACK: u64 = 7 * 24 * 3600;

fn ctx() -> DaemonContext {
    let db = Arc::new(Mutex::new(Database::open_in_memory().unwrap()));
    db.lock()
        .unwrap()
        .create_workspace("ws1", "ws", "/tmp/repo")
        .unwrap();
    DaemonContext {
        db,
        agents: AgentRuntimeState::bootstrap().unwrap(),
        delivery: Arc::new(NoopDelivery),
        worktree_gate: Default::default(),
    }
}

fn cfg() -> crate::config::CrossSessionConfig {
    crate::config::CrossSessionConfig {
        enabled: true,
        max_hops: 4,
        msg_budget: 30,
        deadline_secs: 1800,
    }
}

fn session_row(id: &str, agent: &str, internal: Option<&str>) -> Session {
    Session {
        id: id.to_string(),
        name: id.to_string(),
        workspace_id: "ws1".into(),
        worktree_path: None,
        worktree_branch: None,
        merge_target: None,
        status: SessionStatus::Idle,
        created_at: 0,
        updated_at: 0,
        agent_id: agent.to_string(),
        agent_internal_session_id: internal.map(String::from),
        agent_capabilities: Vec::new(),
        worktree_pending_delete: false,
        pinned_note_paths: Vec::new(),
        launch_options: None,
        env_shells: Vec::new(),
        active_clickup_task_id: None,
        pinned_clickup_task_ids: Vec::new(),
        active_linear_issue_id: None,
        pinned_linear_issue_ids: Vec::new(),
    }
}

fn seed(ctx: &DaemonContext, id: &str, agent: &str, internal: Option<&str>) {
    ctx.db
        .lock()
        .unwrap()
        .create_session(&session_row(id, agent, internal))
        .unwrap();
}

fn stored_threads(ctx: &DaemonContext) -> usize {
    ctx.with_db(|db| Ok(db.cross_session_all_threads()?.len()))
        .unwrap()
}

#[test]
fn a_codex_target_without_a_thread_id_is_not_revivable_and_nothing_is_stored() {
    let ctx = ctx();
    seed(&ctx, "S", "codex", None);

    let r = send_to_session(&ctx, &cfg(), "A", "S", "hola", None).unwrap();

    assert_eq!(r["status"], "inactive_target");
    assert_eq!(r["revivable"], false);
    let hint = r["hint"].as_str().unwrap();
    assert!(hint.contains("no recorded Codex thread"), "{hint}");
    assert!(hint.contains("create_worktree_session"), "{hint}");
    assert_eq!(stored_threads(&ctx), 0);
    assert!(
        ctx.with_db(|db| db.cross_session_undelivered_for("S"))
            .unwrap()
            .is_empty()
    );
}

#[test]
fn a_codex_target_with_a_thread_id_is_revivable() {
    let ctx = ctx();
    seed(&ctx, "S", "codex", Some(U1));

    let r = send_to_session(&ctx, &cfg(), "A", "S", "hola", None).unwrap();

    assert_eq!(r["status"], "inactive_target");
    assert_eq!(r["revivable"], true);
    assert!(
        r["hint"]
            .as_str()
            .unwrap()
            .contains("request_session_resume")
    );
}

#[test]
fn a_claude_code_target_without_a_stored_id_is_revivable() {
    let ctx = ctx();
    seed(&ctx, "S", "claude-code", None);

    let r = send_to_session(&ctx, &cfg(), "A", "S", "hola", None).unwrap();

    assert_eq!(r["status"], "inactive_target");
    assert_eq!(r["revivable"], true);
}

#[test]
fn an_unknown_target_keeps_the_resume_hint() {
    let ctx = ctx();

    let r = send_to_session(&ctx, &cfg(), "A", "ghost", "hola", None).unwrap();

    assert_eq!(r["status"], "inactive_target");
    assert_eq!(r["revivable"], true);
    assert!(
        r["hint"]
            .as_str()
            .unwrap()
            .contains("request_session_resume")
    );
}

#[test]
fn a_relayed_message_is_one_new_thread_with_one_undelivered_message() {
    let db = Database::open_in_memory().unwrap();

    let thread_id = store_relayed_message(&db, &cfg(), "R", "S", "revisa el PR", 1000).unwrap();

    let thread = db.get_cross_session_thread(&thread_id).unwrap().unwrap();
    assert_eq!(thread.originator_session, "R");
    assert_eq!(thread.participants, vec!["R".to_string(), "S".to_string()]);
    assert_eq!(thread.status, "active");
    assert_eq!(thread.msg_count, 1);
    assert_eq!(thread.max_hops, 4);
    assert_eq!(thread.msg_budget, Some(30));
    assert_eq!(thread.deadline_at, Some(1000 + FALLBACK));

    let pending = db.cross_session_undelivered_for("S").unwrap();
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].thread_id, thread_id);
    assert_eq!(pending[0].from_session, "R");
    assert_eq!(pending[0].to_session, "S");
    assert_eq!(pending[0].body, "revisa el PR");
    assert_eq!(pending[0].depth, 1);
    assert_eq!(pending[0].agent_consumed_at, None);
    assert_eq!(db.cross_session_all_threads().unwrap().len(), 1);
}

#[test]
fn two_relayed_messages_get_separate_threads() {
    let db = Database::open_in_memory().unwrap();

    let a = store_relayed_message(&db, &cfg(), "R", "S", "uno", 1000).unwrap();
    let b = store_relayed_message(&db, &cfg(), "R", "S", "dos", 1001).unwrap();

    assert_ne!(a, b);
    assert_eq!(db.cross_session_undelivered_for("S").unwrap().len(), 2);
}

#[test]
fn the_target_can_reply_in_a_relay_thread_after_consuming_it() {
    let ctx = ctx();
    let thread_id = ctx
        .with_db(|db| store_relayed_message(db, &cfg(), "R", "S", "revisa el PR", now_secs()))
        .unwrap();
    for id in ["R", "S"] {
        ctx.agents.mark_live(id, &format!("pty-{id}"));
        ctx.agents
            .record_turn_owner(id, &format!("pty-{id}"), TurnOwner::Group(4242));
    }
    ctx.with_db(|db| {
        let ids: Vec<String> = db
            .cross_session_undelivered_for("S")?
            .into_iter()
            .map(|m| m.id)
            .collect();
        db.mark_cross_session_agent_consumed(&ids, now_secs(), 1800)
    })
    .unwrap();

    let reply = send_to_session(&ctx, &cfg(), "S", "R", "listo", Some(&thread_id)).unwrap();

    assert!(
        matches!(reply["status"].as_str(), Some("queued" | "delivered")),
        "{reply}"
    );
    assert_eq!(reply["thread_id"], thread_id.as_str());
    assert_eq!(reply["thread_status"], "active");
}
