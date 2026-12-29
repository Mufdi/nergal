use super::*;

const UP_TO_041: &[&str] = &[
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
    include_str!("../../migrations/041_session_artifact_history.sql"),
];

fn write_version_41_database(path: &std::path::Path) {
    let conn = Connection::open(path).unwrap();
    conn.execute_batch("PRAGMA foreign_keys=ON;").unwrap();
    conn.execute_batch("CREATE TABLE schema_version (version INTEGER NOT NULL)")
        .unwrap();
    for (index, sql) in UP_TO_041.iter().enumerate() {
        Database::apply_migration(&conn, index as i64 + 1, sql).unwrap();
    }
    conn.execute_batch(
        "INSERT INTO workspaces (id, name, repo_path, created_at)
             VALUES ('w1', 'w1', 'repo', 0);
         INSERT INTO sessions (id, workspace_id, name, status, created_at, updated_at)
             VALUES ('s1', 'w1', 's1', 'idle', 0, 0);",
    )
    .unwrap();
}

fn count(db: &Database, sql: &str) -> i64 {
    db.conn.query_row(sql, [], |row| row.get(0)).unwrap()
}

#[test]
fn marks_survive_a_restart_of_a_version_41_database_that_migrates() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("nergal.db");
    write_version_41_database(&path);

    {
        let db = Database::open_at(&path).unwrap();
        assert!(count(&db, "SELECT MAX(version) FROM schema_version") >= 42);
        assert_eq!(count(&db, "SELECT COUNT(*) FROM sessions"), 1);
        db.conn
            .execute_batch(
                "INSERT INTO viewed_files (session_id, path, digest)
                     VALUES ('s1', 'src/a.ts', 'd1');
                 INSERT INTO viewed_pr_files (workspace_id, pr_number, path, digest)
                     VALUES ('w1', 12, 'a.ts', 'd2');",
            )
            .unwrap();
    }

    let db = Database::open_at(&path).unwrap();
    assert_eq!(count(&db, "SELECT COUNT(*) FROM viewed_files"), 1);
    assert_eq!(count(&db, "SELECT COUNT(*) FROM viewed_pr_files"), 1);
}
