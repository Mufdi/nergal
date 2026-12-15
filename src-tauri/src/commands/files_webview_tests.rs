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
    std::fs::write(base.join("real.md"), "old").unwrap();
    std::os::unix::fs::symlink("real.md", base.join("link.md")).unwrap();

    let refused = crate::commands::openspec::write_artifact_with(&base.join("link.md"), "x", true);
    crate::commands::openspec::write_artifact_file(&base.join("link.md"), "y").unwrap();

    assert!(refused.is_err());
    assert_eq!(std::fs::read_to_string(base.join("real.md")).unwrap(), "y");
}
