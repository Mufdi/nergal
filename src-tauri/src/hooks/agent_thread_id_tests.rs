use super::record_agent_thread_id;
use crate::db::Database;
use crate::hooks::events::HookEvent;
use crate::models::{Session, SessionStatus};

const U1: &str = "0199a1b2-0000-7000-8000-000000000001";
const U2: &str = "0199a1b2-0000-7000-8000-000000000002";

fn seed(db: &Database, id: &str, agent_id: &str, internal: Option<&str>) {
    let _ = db.create_workspace("w", "ws", "/repo");
    let s = Session {
        id: id.to_string(),
        name: id.to_string(),
        workspace_id: "w".into(),
        worktree_path: None,
        worktree_branch: None,
        merge_target: None,
        status: SessionStatus::Idle,
        created_at: 100,
        updated_at: 100,
        agent_id: agent_id.to_string(),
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
    };
    db.create_session(&s).unwrap();
}

fn stored(db: &Database, id: &str) -> Option<String> {
    db.find_session(id)
        .unwrap()
        .unwrap()
        .agent_internal_session_id
}

#[test]
fn the_thread_id_event_cannot_arrive_over_the_hook_socket() {
    let json =
        format!(r#"{{"hook_event_name":"AgentThreadId","session_id":"s","thread_id":"{U1}"}}"#);

    assert!(serde_json::from_str::<HookEvent>(&json).is_err());
}

#[test]
fn the_thread_id_event_belongs_to_its_session_and_sets_no_mode() {
    let ev = HookEvent::AgentThreadId {
        session_id: "s".into(),
        thread_id: U1.into(),
    };

    assert_eq!(ev.session_id(), "s");
    assert_eq!(ev.mcp_mode(), None);
}

#[test]
fn a_valid_uuid_is_stored_for_a_codex_session() {
    let db = Database::open_in_memory().unwrap();
    seed(&db, "c1", "codex", None);

    record_agent_thread_id(&db, "c1", U1);

    assert_eq!(stored(&db, "c1").as_deref(), Some(U1));
}

#[test]
fn a_malformed_thread_id_is_not_stored() {
    let db = Database::open_in_memory().unwrap();
    seed(&db, "c1", "codex", None);

    for bad in [
        "../x",
        "",
        "not-a-uuid",
        "0199a1b2-0000-7000-8000-00000000000z",
    ] {
        record_agent_thread_id(&db, "c1", bad);
        assert_eq!(stored(&db, "c1"), None, "{bad:?}");
    }
}

#[test]
fn another_agents_session_is_not_written() {
    let db = Database::open_in_memory().unwrap();
    seed(&db, "cc1", "claude-code", None);
    seed(&db, "p1", "pi", Some("pi-uuid"));

    record_agent_thread_id(&db, "cc1", U1);
    record_agent_thread_id(&db, "p1", U2);

    assert_eq!(stored(&db, "cc1"), None);
    assert_eq!(stored(&db, "p1").as_deref(), Some("pi-uuid"));
}

#[test]
fn a_thread_id_another_session_already_stores_is_not_taken() {
    let db = Database::open_in_memory().unwrap();
    seed(&db, "r", "codex", Some(U1));
    seed(&db, "s", "codex", None);

    record_agent_thread_id(&db, "s", U1);

    assert_eq!(stored(&db, "s"), None);
    assert_eq!(stored(&db, "r").as_deref(), Some(U1));
}

#[test]
fn reporting_the_value_already_stored_writes_nothing() {
    let db = Database::open_in_memory().unwrap();
    seed(&db, "c1", "codex", Some(U1));

    record_agent_thread_id(&db, "c1", U1);

    assert_eq!(stored(&db, "c1").as_deref(), Some(U1));
    assert_eq!(db.find_session("c1").unwrap().unwrap().updated_at, 100);
}

#[test]
fn a_report_for_a_session_without_a_row_is_ignored() {
    let db = Database::open_in_memory().unwrap();

    record_agent_thread_id(&db, "ghost", U1);

    assert_eq!(db.session_id_for_internal_id(U1).unwrap(), None);
}

#[test]
fn the_owner_of_an_internal_id_is_found() {
    let db = Database::open_in_memory().unwrap();
    seed(&db, "r", "codex", Some(U1));
    seed(&db, "s", "codex", None);

    assert_eq!(
        db.session_id_for_internal_id(U1).unwrap().as_deref(),
        Some("r")
    );
    assert_eq!(db.session_id_for_internal_id(U2).unwrap(), None);
}
