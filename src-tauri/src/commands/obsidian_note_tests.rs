use super::{read_note_if_present, save_note_guarded};
use crate::commands::files::SaveOutcome;
use std::path::Path;

fn put(dir: &Path, rel: &str, body: &str) -> String {
    let path = dir.join(rel);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    std::fs::write(&path, body).unwrap();
    path.display().to_string()
}

fn text(dir: &Path, rel: &str) -> String {
    std::fs::read_to_string(dir.join(rel)).unwrap()
}

fn at(dir: &Path, rel: &str) -> String {
    dir.join(rel).display().to_string()
}

#[test]
fn a_write_compares_the_file_first() {
    let vault = tempfile::tempdir().unwrap();
    let a = put(vault.path(), "a.md", "theirs");

    let changed = save_note_guarded(vault.path(), &a, "mine", Some("old")).unwrap();
    let gone = at(vault.path(), "gone.md");
    let missing = save_note_guarded(vault.path(), &gone, "mine", Some("old")).unwrap();

    assert_eq!(
        changed,
        SaveOutcome::Changed {
            disk: "theirs".into()
        }
    );
    assert_eq!(missing, SaveOutcome::Missing);
    assert_eq!(text(vault.path(), "a.md"), "theirs");
    assert!(!vault.path().join("gone.md").exists());
}

#[test]
fn a_write_that_expects_the_text_on_disk_replaces_it() {
    let vault = tempfile::tempdir().unwrap();
    let a = put(vault.path(), "a.md", "old");

    let outcome = save_note_guarded(vault.path(), &a, "mine", Some("old")).unwrap();

    assert_eq!(outcome, SaveOutcome::Written);
    assert_eq!(text(vault.path(), "a.md"), "mine");
}

#[test]
fn a_write_without_expected_text_creates_the_file_but_no_folder() {
    let vault = tempfile::tempdir().unwrap();

    let new = at(vault.path(), "new.md");
    let created = save_note_guarded(vault.path(), &new, "mine", None).unwrap();
    let lost = at(vault.path(), "no-folder/new.md");

    assert_eq!(created, SaveOutcome::Written);
    assert_eq!(text(vault.path(), "new.md"), "mine");
    assert!(save_note_guarded(vault.path(), &lost, "mine", None).is_err());
    assert_eq!(
        save_note_guarded(vault.path(), &lost, "mine", Some("old")).unwrap(),
        SaveOutcome::Missing
    );
    assert!(!vault.path().join("no-folder").exists());
}

#[test]
fn a_write_outside_the_vault_is_refused() {
    let outer = tempfile::tempdir().unwrap();
    let vault = outer.path().join("vault");
    put(&vault, "a.md", "a");
    put(&vault, "data.json", "{}");
    put(outer.path(), "x.md", "outside");

    let climbed = format!("{}/../x.md", vault.display());
    for path in [climbed.as_str(), "../x.md"] {
        assert!(save_note_guarded(&vault, path, "mine", Some("outside")).is_err());
    }
    let absolute = at(outer.path(), "x.md");
    assert!(save_note_guarded(&vault, &absolute, "mine", Some("outside")).is_err());
    let data = at(&vault, "data.json");
    assert!(save_note_guarded(&vault, &data, "mine", Some("{}")).is_err());

    assert_eq!(text(outer.path(), "x.md"), "outside");
    assert_eq!(text(&vault, "data.json"), "{}");
    assert_eq!(text(&vault, "a.md"), "a");
}

#[cfg(unix)]
#[test]
fn a_write_through_a_link_that_leaves_the_vault_or_markdown_is_refused() {
    use std::os::unix::fs::symlink;

    let outer = tempfile::tempdir().unwrap();
    let vault = outer.path().join("vault");
    put(&vault, "a.md", "a");
    put(&vault, "data.json", "{}");
    put(outer.path(), "x.md", "outside");
    symlink(outer.path().join("x.md"), vault.join("out.md")).unwrap();
    symlink(vault.join("data.json"), vault.join("data.md")).unwrap();
    symlink(vault.join("a.md"), vault.join("alias.json")).unwrap();

    for (rel, expected) in [
        ("out.md", "outside"),
        ("data.md", "{}"),
        ("alias.json", "a"),
    ] {
        let path = at(&vault, rel);
        assert!(
            save_note_guarded(&vault, &path, "mine", Some(expected)).is_err(),
            "{rel}"
        );
    }

    assert_eq!(text(outer.path(), "x.md"), "outside");
    assert_eq!(text(&vault, "data.json"), "{}");
    assert_eq!(text(&vault, "a.md"), "a");
}

#[test]
fn a_write_of_an_issue_note_is_refused() {
    let vault = tempfile::tempdir().unwrap();
    let issue = put(vault.path(), "Projects/Demo/Linear/FRI-7.md", "issue");
    let plain = put(vault.path(), "Projects/Demo/Linear/Notes.md", "notes");

    assert!(save_note_guarded(vault.path(), &issue, "mine", Some("issue")).is_err());
    assert_eq!(text(vault.path(), "Projects/Demo/Linear/FRI-7.md"), "issue");
    assert_eq!(
        save_note_guarded(vault.path(), &plain, "mine", Some("notes")).unwrap(),
        SaveOutcome::Written
    );
}

#[cfg(unix)]
#[test]
fn a_write_through_a_link_to_an_issue_note_is_refused() {
    let vault = tempfile::tempdir().unwrap();
    put(vault.path(), "Projects/Demo/Linear/FRI-7.md", "issue");
    std::os::unix::fs::symlink(
        vault.path().join("Projects/Demo/Linear/FRI-7.md"),
        vault.path().join("shortcut.md"),
    )
    .unwrap();

    let link = at(vault.path(), "shortcut.md");

    assert!(save_note_guarded(vault.path(), &link, "mine", Some("issue")).is_err());
    assert_eq!(text(vault.path(), "Projects/Demo/Linear/FRI-7.md"), "issue");
}

#[test]
fn a_read_answers_the_text_of_the_note() {
    let vault = tempfile::tempdir().unwrap();
    let a = put(vault.path(), "a.md", "body");

    assert_eq!(
        read_note_if_present(vault.path(), &a).unwrap(),
        Some("body".to_string())
    );
}

#[test]
fn a_read_of_a_missing_file_answers_none() {
    let vault = tempfile::tempdir().unwrap();

    for rel in ["gone.md", "no-folder/gone.md"] {
        let path = at(vault.path(), rel);
        assert_eq!(
            read_note_if_present(vault.path(), &path).unwrap(),
            None,
            "{rel}"
        );
    }
}

#[test]
fn a_read_with_a_missing_vault_root_is_an_error() {
    let outer = tempfile::tempdir().unwrap();
    let vault = outer.path().join("unmounted");

    assert!(read_note_if_present(&vault, &at(&vault, "a.md")).is_err());
}

#[test]
fn a_read_outside_the_vault_is_an_error() {
    let vault = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let secret = put(outside.path(), "secret.md", "nope");

    assert!(read_note_if_present(vault.path(), &secret).is_err());
    // A missing file out there must not answer as a deleted note.
    let gone = at(outside.path(), "gone.md");
    assert!(read_note_if_present(vault.path(), &gone).is_err());
}

#[test]
fn a_read_of_bytes_that_are_not_utf8_is_an_error() {
    let vault = tempfile::tempdir().unwrap();
    std::fs::write(vault.path().join("a.md"), [0x61, 0xff, 0xfe]).unwrap();

    assert!(read_note_if_present(vault.path(), &at(vault.path(), "a.md")).is_err());
}
