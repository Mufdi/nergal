use super::*;

fn row(command: &str) -> ActivityEntry {
    ActivityEntry {
        id: 0,
        ts_ms: 1_700_000_000_000,
        transport: "mcp".into(),
        caller_kind: "session".into(),
        caller_session_id: Some("S1".into()),
        caller_label: "x".into(),
        command: command.into(),
        args_summary: "{}".into(),
        destructive: false,
        confirmation: "not_needed".into(),
        outcome: "ok".into(),
        error_reason: None,
        duration_ms: 1,
    }
}

#[test]
fn cheap_writes_cannot_prune_the_calls_that_reach_other_sessions_or_start_agents() {
    for command in [
        "session.send",
        "session.create",
        "session.create-worktree",
        "session.resume",
        "worktree.auto-approve",
    ] {
        let db = Database::open_in_memory().unwrap();
        let evidence = db.insert_agent_activity(&row(command)).unwrap();

        for _ in 0..(RETAINED_ROWS + 50) {
            db.insert_agent_activity(&row("layout.set")).unwrap();
        }

        let rows = db.list_agent_activity(10_000, None).unwrap();
        assert!(
            rows.iter().any(|entry| entry.id == evidence),
            "{command} was pruned by a flood of layout.set"
        );
    }
}
