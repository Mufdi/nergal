use super::inherit_vault_config;
use crate::db::Database;
use crate::obsidian::config::ObsidianConfig;

fn db_with_donor() -> Database {
    let db = Database::open_in_memory().unwrap();
    db.create_workspace("A", "A", "/srv/repo-a").unwrap();
    db.create_workspace("B", "B", "/srv/repo-b").unwrap();
    let donor = ObsidianConfig {
        vault_root: Some("/srv/notes".into()),
        vault_name: Some("notes".into()),
        quick_capture_path: Some("/srv/notes/Inbox.md".into()),
        templates_path: Some("/srv/notes/Templates".into()),
        render_wikilinks: false,
        default_pinned_note_paths: vec!["/srv/notes/pin.md".into()],
        ..ObsidianConfig::defaults()
    };
    db.upsert_obsidian_config("A", &donor).unwrap();
    db
}

#[test]
fn a_new_workspace_inherits_the_shared_vault_only() {
    let db = db_with_donor();
    let dir = tempfile::tempdir().unwrap();

    let stored = inherit_vault_config(&db, "B", &dir.path().join("no-obsidian.toml")).unwrap();

    assert!(stored);
    let b = db.get_obsidian_config("B").unwrap().unwrap();
    assert_eq!(b.vault_root.as_deref(), Some("/srv/notes"));
    assert_eq!(b.vault_name.as_deref(), Some("notes"));
    assert!(!b.render_wikilinks);
    assert_eq!(b.quick_capture_path, None);
    assert_eq!(b.templates_path, None);
    assert!(b.default_pinned_note_paths.is_empty());
}

#[test]
fn a_workspace_with_its_own_settings_inherits_nothing() {
    let db = db_with_donor();
    let dir = tempfile::tempdir().unwrap();
    let own = ObsidianConfig {
        vault_root: Some("/srv/own".into()),
        ..ObsidianConfig::defaults()
    };
    db.upsert_obsidian_config("B", &own).unwrap();

    let stored = inherit_vault_config(&db, "B", &dir.path().join("no-obsidian.toml")).unwrap();

    assert!(!stored);
    let b = db.get_obsidian_config("B").unwrap().unwrap();
    assert_eq!(b.vault_root.as_deref(), Some("/srv/own"));
    assert_eq!(b.vault_name, None);
}
