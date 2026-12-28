use super::*;

#[cfg(unix)]
fn base_with_dangling_link() -> (tempfile::TempDir, std::path::PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let base = dir.path().canonicalize().unwrap();
    std::os::unix::fs::symlink("later.md", base.join("notes.md")).unwrap();
    (dir, base)
}

#[cfg(unix)]
#[test]
fn the_editor_save_still_writes_through_a_dangling_symlink() {
    let (_dir, base) = base_with_dangling_link();

    save_file_as_is(&base, "notes.md", "saved").unwrap();

    assert_eq!(
        std::fs::read_to_string(base.join("later.md")).unwrap(),
        "saved"
    );
}

#[cfg(unix)]
#[test]
fn the_ctl_write_refuses_a_dangling_symlink() {
    let (_dir, base) = base_with_dangling_link();

    let result = crate::fs_guard::resolve_within_base_strict(&base, "notes.md");

    assert!(result.is_err());
    assert!(!base.join("later.md").exists());
}

#[cfg(unix)]
#[test]
fn the_webview_openspec_write_still_follows_a_symlink_and_the_ctl_one_does_not() {
    let dir = tempfile::tempdir().unwrap();
    let base = dir.path().canonicalize().unwrap();
    let change = base.join("changes/demo");
    std::fs::create_dir_all(&change).unwrap();
    std::fs::write(change.join("real.md"), "old").unwrap();
    std::os::unix::fs::symlink("real.md", change.join("link.md")).unwrap();

    let refused =
        crate::commands::openspec::write_artifact_with(&change.join("link.md"), "x", true);
    let saved = crate::commands::openspec::write_artifact_guarded(
        &base,
        "demo",
        "link.md",
        "y",
        Some("old"),
    );

    assert!(refused.is_err());
    assert_eq!(saved, Ok(SaveOutcome::Written));
    assert_eq!(
        std::fs::read_to_string(change.join("real.md")).unwrap(),
        "y"
    );
}

const ESCAPE: &str = "path escapes the session directory";

#[cfg(unix)]
#[test]
fn the_ctl_write_core_refuses_a_dangling_symlink_at_resolution() {
    let (_dir, base) = base_with_dangling_link();

    let err = write_file_core(&base, "notes.md", "x").unwrap_err();

    assert_eq!(err, ESCAPE);
    assert!(!base.join("later.md").exists());
}

#[cfg(unix)]
#[test]
fn the_ctl_conflict_write_refuses_a_dangling_symlink_at_resolution() {
    use std::sync::{Arc, Mutex};

    let (_dir, base) = base_with_dangling_link();
    let db: crate::db::SharedDb =
        Arc::new(Mutex::new(crate::db::Database::open_in_memory().unwrap()));
    {
        let db = db.lock().unwrap();
        db.create_workspace("W1", "W1", &base.to_string_lossy())
            .unwrap();
        db.create_session(&crate::ctl::fake_host::session_row("S1", "W1", "S1"))
            .unwrap();
    }

    let ctl = crate::commands::conflicts::conflict_resolve_with(&db, "S1", "notes.md", "x", true);
    let webview =
        crate::commands::conflicts::conflict_resolve_with(&db, "S1", "notes.md", "x", false);

    assert_eq!(ctl.unwrap_err(), ESCAPE);
    assert_ne!(webview.unwrap_err(), ESCAPE);
}
