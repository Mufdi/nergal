use super::*;
use crate::agents::claude_code::artifact_history_tests::{World, plain};

const UP_TO_40: &[&str] = &[
    include_str!("../../migrations/001_initial.sql"),
    include_str!("../../migrations/002_merge_target.sql"),
    include_str!("../../migrations/003_annotations.sql"),
    include_str!("../../migrations/004_annotation_highlight_source.sql"),
    include_str!("../../migrations/005_spec_annotations.sql"),
    include_str!("../../migrations/006_scratchpad.sql"),
    include_str!("../../migrations/007_agent_id.sql"),
    include_str!("../../migrations/008_obsidian_config.sql"),
    include_str!("../../migrations/009_obsidian_search_subdir.sql"),
    include_str!("../../migrations/010_pinned_notes.sql"),
    include_str!("../../migrations/011_launch_options.sql"),
    include_str!("../../migrations/012_workspace_openspec_dir.sql"),
    include_str!("../../migrations/013_env_shells.sql"),
    include_str!("../../migrations/014_env_shell_suggestions.sql"),
    include_str!("../../migrations/015_clickup_mirror.sql"),
    include_str!("../../migrations/016_clickup_stale_since.sql"),
    include_str!("../../migrations/017_clickup_user_id.sql"),
    include_str!("../../migrations/018_clickup_session_binding.sql"),
    include_str!("../../migrations/019_clickup_closed_out.sql"),
    include_str!("../../migrations/020_clickup_status_type.sql"),
    include_str!("../../migrations/021_session_summaries.sql"),
    include_str!("../../migrations/022_session_transcripts.sql"),
    include_str!("../../migrations/023_linear_mirror.sql"),
    include_str!("../../migrations/024_linear_session_binding.sql"),
    include_str!("../../migrations/025_linear_workspaces.sql"),
    include_str!("../../migrations/026_linear_closed_out.sql"),
    include_str!("../../migrations/027_linear_estimation_type.sql"),
    include_str!("../../migrations/028_cross_session.sql"),
    include_str!("../../migrations/029_workspace_sort_order.sql"),
    include_str!("../../migrations/030_workspace_plans_dir.sql"),
    include_str!("../../migrations/031_session_child_fk_cascade.sql"),
    include_str!("../../migrations/032_clickup_subdata_indexes.sql"),
    include_str!("../../migrations/033_obsidian_default_pinned_notes.sql"),
    include_str!("../../migrations/034_session_layout.sql"),
    include_str!("../../migrations/035_codex_rename_pending.sql"),
    include_str!("../../migrations/036_cross_session_thread_summary.sql"),
    include_str!("../../migrations/037_agent_activity.sql"),
    include_str!("../../migrations/038_agent_activity_peer.sql"),
    include_str!("../../migrations/039_workspace_archived.sql"),
    include_str!("../../migrations/040_session_summaries_fts.sql"),
];

fn database_of_version_40(path: &std::path::Path) {
    let conn = Connection::open(path).unwrap();
    conn.execute_batch("PRAGMA foreign_keys=ON;").unwrap();
    conn.execute_batch("CREATE TABLE schema_version (version INTEGER NOT NULL)")
        .unwrap();
    for (i, sql) in UP_TO_40.iter().enumerate() {
        Database::apply_migration(&conn, i as i64 + 1, sql).unwrap();
    }
    conn.execute_batch(
        "INSERT INTO workspaces (id, name, repo_path, created_at, sort_order)
            VALUES ('ws1', 'ws', '/repo', 10, 0);
         INSERT INTO sessions (id, workspace_id, name, created_at, updated_at, agent_internal_session_id)
            VALUES ('s1', 'ws1', 'fix', 1, 2, 'c1');",
    )
    .unwrap();
}

#[test]
fn the_upgrade_keeps_every_session() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("nergal.db");
    database_of_version_40(&path);
    let conn = Connection::open(&path).unwrap();
    conn.execute_batch("PRAGMA foreign_keys=ON;").unwrap();
    let db = Database { conn };

    db.migrate().unwrap();

    let session = db.find_session("s1").unwrap().unwrap();
    assert_eq!(session.agent_internal_session_id.as_deref(), Some("c1"));
    assert_eq!(session.agent_id, "claude-code");
    let w = World::with(Arc::new(Mutex::new(db)));
    assert_eq!(w.publishes_stored("s1"), 0);

    w.transcript("c1", &[plain("10:00", "a1", "Report")]);
    let entries = w.list("s1");

    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].id, "a1");
    assert_eq!(w.publishes_stored("s1"), 1);
}

#[test]
fn deleting_removes_the_memory() {
    let w = World::new();
    w.session("s1", "claude-code", "c1");
    w.session("s2", "claude-code", "c1");
    w.transcript("c1", &[plain("10:00", "a1", "Report")]);
    w.list("s1");
    w.list("s2");
    assert_eq!(w.publishes_stored("s1"), 1);
    assert_eq!(w.publishes_stored("s2"), 1);

    w.db.lock().unwrap().delete_session("s1").unwrap();

    assert_eq!(w.rows_stored("s1"), 0);
    let ids: Vec<String> = w.list("s2").into_iter().map(|e| e.id).collect();
    assert_eq!(ids, ["a1"]);

    w.db.lock().unwrap().delete_workspace("ws1").unwrap();

    assert_eq!(w.rows_stored("s2"), 0);
}
