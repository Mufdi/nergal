use std::path::Path;

use rusqlite::types::Value;

use super::*;

const UP_TO_38: &[&str] = &[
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
];

fn connect(path: &Path) -> Database {
    let conn = Connection::open(path).unwrap();
    conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON;")
        .unwrap();
    Database { conn }
}

fn open(path: &Path) -> Database {
    let db = connect(path);
    db.migrate().unwrap();
    db
}

fn database_of_version_38(path: &Path) {
    let db = connect(path);
    db.conn
        .execute_batch("CREATE TABLE schema_version (version INTEGER NOT NULL)")
        .unwrap();
    assert_eq!(UP_TO_38.len(), 38);
    for (i, sql) in UP_TO_38.iter().enumerate() {
        Database::apply_migration(&db.conn, i as i64 + 1, sql).unwrap();
    }
    db.conn
        .execute_batch(
            "INSERT INTO workspaces (id, name, repo_path, created_at, sort_order)
                VALUES ('w1', 'api', '/repo/api', 10, 0), ('w2', 'web', '/repo/web', 20, 1);
             INSERT INTO sessions (id, workspace_id, name, worktree_path, worktree_branch, merge_target,
                    created_at, updated_at, pinned_note_paths, agent_internal_session_id)
                VALUES ('s1', 'w1', 'fix', '/repo/api/wt', 'nergal/a', 'main', 1, 2, '[\"n.md\"]', 'c1'),
                       ('s2', 'w2', 'docs', NULL, NULL, NULL, 3, 4, NULL, NULL);
             INSERT INTO annotations (id, session_id, type, target) VALUES ('a1', 's1', 'comment', 't');
             INSERT INTO spec_annotations (id, spec_key, type, target) VALUES ('p1', 'k', 'comment', 't');
             INSERT INTO tasks (id, session_id, subject, created_at, updated_at) VALUES ('t1', 's1', 'x', 1, 2);
             INSERT INTO cost_summaries (session_id, input_tokens, updated_at) VALUES ('s1', 42, 3);
             INSERT INTO session_summaries (session_id, summary, updated_at) VALUES ('s1', 'did', 3);
             INSERT INTO session_transcripts (session_id, transcript_path, last_stop_at) VALUES ('s1', '/t', 3);
             INSERT INTO obsidian_config (workspace_id, vault_root, updated_at) VALUES ('w1', '/vault', 1);
             INSERT INTO workspace_config (workspace_id, openspec_dir, updated_at) VALUES ('w1', '/os', 1);
             INSERT INTO session_layout (id, layout, updated_at) VALUES (1, '{}', 1);
             INSERT INTO scratchpad_meta (tab_id, position, created_at, last_modified) VALUES ('n', 0, 1, 1);
             INSERT INTO floating_panel_geometry (panel_id, geometry_json) VALUES ('g', '{}');
             INSERT INTO cross_session_threads (id, originator_session, participants, max_hops, created_at)
                VALUES ('th', 's1', 's1|s2', 4, 1);
             INSERT INTO cross_session_messages (id, thread_id, from_session, to_session, body, depth, dedup_key, created_at)
                VALUES ('m1', 'th', 's1', 's2', 'hi', 1, 'd', 1);
             INSERT INTO agent_activity (ts_ms, transport, caller_kind, caller_label, command, args_summary,
                    destructive, confirmation, outcome, duration_ms)
                VALUES (1, 'cli', 'session', 'l', 'c', '', 0, 'none', 'ok', 1);
             INSERT INTO linear_teams (id, name, key, synced_at) VALUES ('lt', 'T', 'T', 1);
             INSERT INTO linear_issues (id, team_id, title) VALUES ('li', 'lt', 'issue');",
        )
        .unwrap();
}

type Dump = Vec<(String, String, Vec<Vec<Value>>)>;

fn tables_with_their_columns(db: &Database) -> Vec<(String, String)> {
    let mut stmt = db
        .conn
        .prepare(
            "SELECT m.name, group_concat('\"' || c.name || '\"') FROM sqlite_master m, pragma_table_info(m.name) c
             WHERE m.type = 'table' AND m.name NOT LIKE 'sqlite_%' AND m.name <> 'schema_version'
             GROUP BY m.name ORDER BY m.name",
        )
        .unwrap();
    stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap()
}

fn dump(db: &Database, tables: &[(String, String)]) -> Dump {
    tables
        .iter()
        .map(|(table, columns)| {
            let mut stmt = db
                .conn
                .prepare(&format!("SELECT {columns} FROM \"{table}\" ORDER BY rowid"))
                .unwrap();
            let width = stmt.column_count();
            let rows = stmt
                .query_map([], |r| (0..width).map(|i| r.get::<_, Value>(i)).collect())
                .unwrap()
                .collect::<rusqlite::Result<_>>()
                .unwrap();
            (table.clone(), columns.clone(), rows)
        })
        .collect()
}

fn ids(workspaces: &[Workspace]) -> Vec<&str> {
    workspaces.iter().map(|w| w.id.as_str()).collect()
}

#[test]
fn an_upgraded_database_shows_every_workspace() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("nergal.db");
    database_of_version_38(&path);
    let (tables, before) = {
        let db = connect(&path);
        let tables = tables_with_their_columns(&db);
        let before = dump(&db, &tables);
        (tables, before)
    };

    let db = open(&path);

    let version: i64 = db
        .conn
        .query_row("SELECT MAX(version) FROM schema_version", [], |r| r.get(0))
        .unwrap();
    assert!(version > 38, "no migration ran, still at {version}");
    let visible_rows: i64 = db
        .conn
        .query_row(
            "SELECT COUNT(*) FROM workspaces WHERE archived_at IS NULL",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(visible_rows, 2);
    assert_eq!(dump(&db, &tables), before, "a row was lost or changed");
    let broken: i64 = db
        .conn
        .query_row("SELECT COUNT(*) FROM pragma_foreign_key_check", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(broken, 0);
    assert_eq!(ids(&db.get_workspaces().unwrap()), ["w1", "w2"]);
    assert!(db.get_archived_workspaces().unwrap().is_empty());

    drop(db);
    assert_eq!(ids(&open(&path).get_workspaces().unwrap()), ["w1", "w2"]);
}

#[test]
fn archive_keeps_the_workspace_data() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("nergal.db");
    let worktree = dir.path().join("wt");
    std::fs::create_dir_all(&worktree).unwrap();
    {
        let db = open(&path);
        db.create_workspace("w1", "w1", "/repo/w1").unwrap();
        db.create_workspace("w2", "w2", "/repo/w2").unwrap();
        let mut row = crate::ctl::fake_host::session_row("s1", "w1", "s1");
        row.worktree_path = Some(worktree.clone());
        row.worktree_branch = Some("nergal/a".into());
        row.merge_target = Some("main".into());
        db.create_session(&row).unwrap();
        db.conn
            .execute(
                "UPDATE sessions SET pinned_note_paths = '[\"n.md\"]' WHERE id = 's1'",
                [],
            )
            .unwrap();
        db.set_workspace_openspec_dir("w1", Some("/specs")).unwrap();

        db.set_workspace_archived("w1", true).unwrap();
    }

    let db = open(&path);

    assert_eq!(ids(&db.get_workspaces().unwrap()), ["w2"]);
    let archived = db.get_archived_workspaces().unwrap();
    assert_eq!(ids(&archived), ["w1"]);
    let session = &archived[0].sessions[0];
    assert_eq!(session.id, "s1");
    assert_eq!(session.worktree_branch.as_deref(), Some("nergal/a"));
    assert_eq!(session.merge_target.as_deref(), Some("main"));
    assert_eq!(session.pinned_note_paths.len(), 1);
    assert!(session.pinned_note_paths[0].ends_with("n.md"));
    assert_eq!(
        db.get_workspace_openspec_dir("w1").unwrap().as_deref(),
        Some("/specs")
    );
    assert!(worktree.is_dir());
}

#[test]
fn reorder_works_while_a_workspace_is_archived() {
    let db = Database::open_in_memory().unwrap();
    for id in ["w1", "w2", "w3"] {
        db.create_workspace(id, id, &format!("/repo/{id}")).unwrap();
    }
    db.set_workspace_archived("w2", true).unwrap();

    db.set_workspace_order(&["w3".to_string(), "w1".to_string()])
        .unwrap();

    assert_eq!(ids(&db.get_workspaces().unwrap()), ["w3", "w1"]);
    assert_eq!(ids(&db.get_archived_workspaces().unwrap()), ["w2"]);
}
