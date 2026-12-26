use super::inherit_vault_config;
use crate::commands::create_workspace_for_user;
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

    let stored = inherit_vault_config(&db, "B").unwrap();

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
    let own = ObsidianConfig {
        vault_root: Some("/srv/own".into()),
        ..ObsidianConfig::defaults()
    };
    db.upsert_obsidian_config("B", &own).unwrap();

    let stored = inherit_vault_config(&db, "B").unwrap();

    assert!(!stored);
    let b = db.get_obsidian_config("B").unwrap().unwrap();
    assert_eq!(b.vault_root.as_deref(), Some("/srv/own"));
    assert_eq!(b.vault_name, None);
}

#[test]
fn the_vault_reaches_a_workspace_that_the_user_adds() {
    let db = db_with_donor();
    let folder = tempfile::tempdir().unwrap();

    let added = create_workspace_for_user(&db, folder.path()).unwrap();

    let stored = db.get_obsidian_config(&added.id).unwrap().unwrap();
    assert_eq!(stored.vault_root.as_deref(), Some("/srv/notes"));
    assert_eq!(stored.quick_capture_path, None);
}

#[test]
fn adding_an_existing_workspace_again_stores_nothing() {
    let db = db_with_donor();
    let folder = tempfile::tempdir().unwrap();
    let path = dunce::canonicalize(folder.path()).unwrap();
    db.create_workspace("C", "C", &path.to_string_lossy())
        .unwrap();

    let added = create_workspace_for_user(&db, folder.path()).unwrap();

    assert_eq!(added.id, "C");
    assert!(db.get_obsidian_config("C").unwrap().is_none());
}

#[test]
fn a_vault_from_the_override_file_only_is_not_stored() {
    let db = Database::open_in_memory().unwrap();
    db.create_workspace("A", "A", "/srv/repo-a").unwrap();
    db.create_workspace("B", "B", "/srv/repo-b").unwrap();
    db.upsert_obsidian_config("A", &ObsidianConfig::defaults())
        .unwrap();

    assert!(!inherit_vault_config(&db, "B").unwrap());
    assert!(db.get_obsidian_config("B").unwrap().is_none());
}

#[test]
fn a_failure_to_store_the_vault_does_not_stop_the_workspace() {
    let db = db_with_donor();
    let folder = tempfile::tempdir().unwrap();
    db.conn()
        .execute_batch(
            "CREATE TRIGGER refuse BEFORE INSERT ON obsidian_config
             BEGIN SELECT RAISE(ABORT, 'refused'); END;",
        )
        .unwrap();

    let added = create_workspace_for_user(&db, folder.path()).unwrap();

    let all = db.get_all_workspaces().unwrap();
    assert!(all.iter().any(|w| w.id == added.id));
    assert!(db.get_obsidian_config(&added.id).unwrap().is_none());
}

#[test]
fn an_archived_workspace_shares_no_vault() {
    let db = db_with_donor();
    db.create_workspace("C", "C", "/srv/repo-c").unwrap();
    let active = ObsidianConfig {
        vault_root: Some("/srv/active".into()),
        ..ObsidianConfig::defaults()
    };
    db.set_workspace_archived("A", true).unwrap();

    assert!(!inherit_vault_config(&db, "B").unwrap());

    db.upsert_obsidian_config("C", &active).unwrap();
    assert!(inherit_vault_config(&db, "B").unwrap());
    let b = db.get_obsidian_config("B").unwrap().unwrap();
    assert_eq!(b.vault_root.as_deref(), Some("/srv/active"));
}

#[test]
fn different_vaults_share_nothing() {
    let db = db_with_donor();
    db.create_workspace("C", "C", "/srv/repo-c").unwrap();
    let mut other = ObsidianConfig {
        vault_root: Some("/srv/other".into()),
        ..ObsidianConfig::defaults()
    };
    db.upsert_obsidian_config("C", &other).unwrap();

    assert!(!inherit_vault_config(&db, "B").unwrap());
    assert!(db.get_obsidian_config("B").unwrap().is_none());

    other.vault_root = Some("/srv/notes".into());
    db.upsert_obsidian_config("C", &other).unwrap();
    assert!(inherit_vault_config(&db, "B").unwrap());
}
