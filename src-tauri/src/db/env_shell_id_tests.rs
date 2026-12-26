use crate::db::Database;
use crate::models::{EnvShellDef, Session, SessionStatus};

#[test]
fn the_stored_tab_keeps_the_id() {
    let db = Database::open_in_memory().unwrap();
    db.create_workspace("w", "ws", "/repo").unwrap();
    db.create_session(&Session {
        id: "s1".into(),
        name: "s1".into(),
        workspace_id: "w".into(),
        worktree_path: None,
        worktree_branch: None,
        merge_target: None,
        status: SessionStatus::Idle,
        created_at: 1,
        updated_at: 1,
        agent_id: "claude-code".into(),
        agent_internal_session_id: None,
        agent_capabilities: Vec::new(),
        worktree_pending_delete: false,
        pinned_note_paths: Vec::new(),
        launch_options: None,
        env_shells: Vec::new(),
        active_clickup_task_id: None,
        pinned_clickup_task_ids: Vec::new(),
        active_linear_issue_id: None,
        pinned_linear_issue_ids: Vec::new(),
    })
    .unwrap();
    let defs: Vec<EnvShellDef> = serde_json::from_str(
        r#"[{"label":"api","command":"pnpm dev","cwd":null,"shell_id":"env-1"},
            {"label":"api","command":"pnpm dev","cwd":null}]"#,
    )
    .unwrap();

    db.update_session_env_shells("s1", &defs).unwrap();
    let stored = db.find_session("s1").unwrap().unwrap().env_shells;
    let stored = serde_json::to_value(stored).unwrap();

    assert_eq!(stored[0]["shell_id"], serde_json::json!("env-1"));
    assert!(!stored[1].as_object().unwrap().contains_key("shell_id"));
}
