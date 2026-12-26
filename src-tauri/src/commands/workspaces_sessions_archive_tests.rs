use super::*;
use crate::db::Database;

#[test]
fn adding_the_folder_of_an_archived_workspace_fails() {
    let dir = tempfile::tempdir().unwrap();
    let repo = dir.path().join("api");
    std::fs::create_dir_all(&repo).unwrap();
    let db = Database::open_in_memory().unwrap();
    let id = create_workspace_core(&db, &repo).unwrap().workspace.id;
    db.set_workspace_archived(&id, true).unwrap();

    let result = create_workspace_core(&db, &repo).map(|made| made.created);

    assert_eq!(
        result.unwrap_err(),
        "This folder belongs to an archived workspace. Restore it from the Archived section."
    );
    assert!(db.get_workspaces().unwrap().is_empty());
    let archived = db.get_archived_workspaces().unwrap();
    assert_eq!(archived.len(), 1);
    assert_eq!(archived[0].id, id);
}
