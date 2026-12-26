use serde_json::json;

use crate::db::Database;
use crate::obsidian::config::{ObsidianConfig, normalize_file_channels};

fn db_with(workspaces: &[&str]) -> Database {
    let db = Database::open_in_memory().unwrap();
    for id in workspaces {
        db.create_workspace(id, id, &format!("/srv/repo-{id}"))
            .unwrap();
    }
    db
}

// Raw SQL: the retired columns have no field on the config type, yet an earlier version reads them.
fn seed_retired(db: &Database, workspace: &str) {
    let changed = db
        .conn()
        .execute(
            "UPDATE obsidian_config SET session_log_path = '/srv/notes/log.md', \
             moc_path = '/srv/notes/MOCs', backlinks_enabled = 1 WHERE workspace_id = ?1",
            [workspace],
        )
        .unwrap();
    assert_eq!(changed, 1);
}

fn retired(db: &Database, workspace: &str) -> (Option<String>, Option<String>, i64) {
    db.conn()
        .query_row(
            "SELECT session_log_path, moc_path, backlinks_enabled \
             FROM obsidian_config WHERE workspace_id = ?1",
            [workspace],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap()
}

fn seeded_retired() -> (Option<String>, Option<String>, i64) {
    (
        Some("/srv/notes/log.md".to_string()),
        Some("/srv/notes/MOCs".to_string()),
        1,
    )
}

#[test]
fn per_workspace_configuration() {
    let db = db_with(&["A", "B"]);
    let a = ObsidianConfig {
        vault_root: Some("/srv/a".into()),
        vault_name: Some("name-a".into()),
        quick_capture_path: Some("/srv/a/Inbox.md".into()),
        templates_path: Some("/srv/a/Templates".into()),
        render_wikilinks: false,
        search_subdir: Some("Projects".into()),
        default_pinned_note_paths: vec!["/srv/a/pin.md".into()],
        ..ObsidianConfig::defaults()
    };
    let b = ObsidianConfig {
        vault_root: Some("/srv/b".into()),
        templates_path: Some("/srv/b/T".into()),
        ..ObsidianConfig::defaults()
    };
    db.upsert_obsidian_config("A", &a).unwrap();
    db.upsert_obsidian_config("B", &b).unwrap();
    seed_retired(&db, "A");

    let read_a = db.get_obsidian_config("A").unwrap().unwrap();
    let read_b = db.get_obsidian_config("B").unwrap().unwrap();

    assert_eq!(read_a.vault_root.as_deref(), Some("/srv/a"));
    assert_eq!(read_a.vault_name.as_deref(), Some("name-a"));
    assert_eq!(
        read_a.quick_capture_path.as_deref(),
        Some("/srv/a/Inbox.md")
    );
    assert_eq!(read_a.templates_path.as_deref(), Some("/srv/a/Templates"));
    assert!(!read_a.render_wikilinks);
    assert_eq!(read_a.search_subdir.as_deref(), Some("Projects"));
    assert_eq!(read_a.default_pinned_note_paths, ["/srv/a/pin.md"]);
    assert_eq!(read_b.vault_root.as_deref(), Some("/srv/b"));
    assert_eq!(read_b.vault_name, None);
    assert_eq!(read_b.quick_capture_path, None);
    assert_eq!(read_b.templates_path.as_deref(), Some("/srv/b/T"));
    assert!(read_b.render_wikilinks);
    assert_eq!(read_b.search_subdir, None);
    assert!(read_b.default_pinned_note_paths.is_empty());
}

#[test]
fn an_old_settings_payload_keeps_the_stored_values() {
    let db = db_with(&["W1"]);
    db.upsert_obsidian_config("W1", &ObsidianConfig::defaults())
        .unwrap();
    seed_retired(&db, "W1");
    let payload = json!({
        "vault_root": "/srv/notes",
        "vault_name": null,
        "session_log_path": "/srv/notes/other.md",
        "quick_capture_path": null,
        "moc_path": "/srv/notes/OtherMOCs",
        "templates_path": null,
        "backlinks_enabled": false,
        "render_wikilinks": false,
        "search_subdir": null,
        "default_pinned_note_paths": [],
    });

    let mut cfg: ObsidianConfig = serde_json::from_value(payload).unwrap();
    normalize_file_channels(&mut cfg);
    db.upsert_obsidian_config("W1", &cfg).unwrap();

    assert!(
        !db.get_obsidian_config("W1")
            .unwrap()
            .unwrap()
            .render_wikilinks
    );
    assert_eq!(retired(&db, "W1"), seeded_retired());
}
