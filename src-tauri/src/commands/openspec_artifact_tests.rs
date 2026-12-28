use super::*;
use crate::commands::files::SaveOutcome;
use std::fs;
use std::path::{Path, PathBuf};

fn put(openspec: &Path, path: &str, content: &str) {
    let file = openspec.join(path);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, content).unwrap();
}

fn text(openspec: &Path, path: &str) -> String {
    fs::read_to_string(openspec.join(path)).unwrap()
}

// Contents and links are part of the picture: a refusal must neither rewrite a file nor add one.
fn snapshot(root: &Path) -> Vec<(PathBuf, Option<Vec<u8>>)> {
    fn walk(dir: &Path, out: &mut Vec<(PathBuf, Option<Vec<u8>>)>) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            let kind = fs::symlink_metadata(&path).unwrap().file_type();
            if kind.is_dir() {
                out.push((path.clone(), None));
                walk(&path, out);
            } else {
                out.push((path.clone(), fs::read(&path).ok()));
            }
        }
    }
    let mut out = Vec::new();
    walk(root, &mut out);
    out.sort();
    out
}

fn tree() -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let openspec = tmp.path().join("openspec");
    put(&openspec, "changes/demo/proposal.md", "agent");
    put(&openspec, "changes/demo/.openspec.yaml", "schema: lean\n");
    put(
        &openspec,
        "changes/archive/2026-01-01-old/proposal.md",
        "kept",
    );
    put(&openspec, "specs/cap/spec.md", "master");
    (tmp, openspec)
}

#[test]
fn the_artifact_write_compares_the_file_first() {
    let (_tmp, openspec) = tree();
    let before = snapshot(&openspec);

    let changed =
        write_artifact_guarded(&openspec, "demo", "proposal.md", "mine", Some("old")).unwrap();
    let gone = write_artifact_guarded(&openspec, "demo", "gone.md", "mine", Some("old")).unwrap();
    let moved = write_artifact_guarded(&openspec, "moved", "plan.md", "mine", Some("old")).unwrap();

    assert_eq!(
        changed,
        SaveOutcome::Changed {
            disk: "agent".into()
        }
    );
    assert_eq!(gone, SaveOutcome::Missing);
    assert_eq!(moved, SaveOutcome::Missing);
    assert_eq!(snapshot(&openspec), before);
}

#[test]
fn a_matching_write_of_an_active_change_reaches_the_file() {
    let (_tmp, openspec) = tree();

    let saved =
        write_artifact_guarded(&openspec, "demo", "proposal.md", "mine", Some("agent")).unwrap();
    let created = write_artifact_guarded(&openspec, "demo", "new.md", "fresh", None).unwrap();

    assert_eq!(saved, SaveOutcome::Written);
    assert_eq!(created, SaveOutcome::Written);
    assert_eq!(text(&openspec, "changes/demo/proposal.md"), "mine");
    assert_eq!(text(&openspec, "changes/demo/new.md"), "fresh");
}

#[test]
fn a_write_that_expects_no_file_creates_nothing_for_a_missing_change() {
    let (_tmp, openspec) = tree();
    let before = snapshot(&openspec);

    assert!(write_artifact_guarded(&openspec, "gone", "a.md", "mine", None).is_err());

    assert_eq!(snapshot(&openspec), before);
}

#[test]
fn the_artifact_write_refuses_what_is_not_an_active_change() {
    let (_tmp, openspec) = tree();
    let before = snapshot(&openspec);
    let refused = [
        ("_master", "specs/cap/spec.md", "master"),
        ("archive/2026-01-01-old", "proposal.md", "kept"),
        ("./archive/2026-01-01-old", "proposal.md", "kept"),
        ("archive", "2026-01-01-old/proposal.md", "kept"),
        ("", "demo/proposal.md", "agent"),
        ("", "archive/2026-01-01-old/proposal.md", "kept"),
        (".", "demo/proposal.md", "agent"),
        ("demo", "../x.md", "agent"),
        ("demo", ".openspec.yaml", "schema: lean\n"),
    ];

    for (change, artifact, held) in refused {
        for expected in [None, Some(held)] {
            let result = write_artifact_guarded(&openspec, change, artifact, "mine", expected);
            assert!(
                result.is_err(),
                "{change:?} {artifact:?} {expected:?} answered {result:?}"
            );
        }
    }

    assert_eq!(snapshot(&openspec), before);
}

#[cfg(unix)]
#[test]
fn the_artifact_write_refuses_links_that_leave_the_change() {
    use std::os::unix::fs::symlink;
    let (tmp, openspec) = tree();
    let outside = tmp.path().join("outside.md");
    fs::write(&outside, "secret").unwrap();
    symlink(&outside, openspec.join("changes/demo/out.md")).unwrap();
    symlink(
        openspec.join("changes/archive/2026-01-01-old"),
        openspec.join("changes/shortcut"),
    )
    .unwrap();
    let before = snapshot(&openspec);

    for (change, artifact, held) in [
        ("demo", "out.md", "secret"),
        ("shortcut", "proposal.md", "kept"),
    ] {
        for expected in [None, Some(held)] {
            let result = write_artifact_guarded(&openspec, change, artifact, "mine", expected);
            assert!(
                result.is_err(),
                "{change:?} {artifact:?} {expected:?} answered {result:?}"
            );
        }
    }

    assert_eq!(snapshot(&openspec), before);
    assert_eq!(fs::read_to_string(outside).unwrap(), "secret");
}

#[test]
fn the_window_write_creates_no_folder_where_the_agent_write_does() {
    let (_tmp, openspec) = tree();
    let before = snapshot(&openspec);

    let expecting_text =
        write_artifact_guarded(&openspec, "demo", "specs/cap/spec.md", "mine", Some("old"))
            .unwrap();
    let expecting_nothing =
        write_artifact_guarded(&openspec, "demo", "specs/cap/spec.md", "mine", None);

    assert_eq!(expecting_text, SaveOutcome::Missing);
    assert!(expecting_nothing.is_err());
    assert_eq!(snapshot(&openspec), before);

    let path = writable_artifact_path(&openspec, "demo", "specs/cap/spec.md").unwrap();
    write_artifact_with(&path, "from the agent", true).unwrap();
    assert_eq!(
        text(&openspec, "changes/demo/specs/cap/spec.md"),
        "from the agent"
    );
}

#[test]
fn a_missing_artifact_reads_as_none() {
    let (_tmp, openspec) = tree();

    let present = read_artifact_if_present(&openspec, "demo", "proposal.md").unwrap();
    let missing = read_artifact_if_present(&openspec, "demo", "design.md").unwrap();
    let nested = read_artifact_if_present(&openspec, "demo", "specs/cap/spec.md").unwrap();

    assert_eq!(present.as_deref(), Some("agent"));
    assert_eq!(missing, None);
    assert_eq!(nested, None);
}

#[test]
fn an_archived_change_is_still_read_by_its_name() {
    let (_tmp, openspec) = tree();

    let read = read_artifact_if_present(&openspec, "2026-01-01-old", "proposal.md").unwrap();

    assert_eq!(read.as_deref(), Some("kept"));
}

#[test]
fn a_missing_change_reads_as_none_with_and_without_an_archive_folder() {
    let (_tmp, openspec) = tree();
    assert_eq!(
        read_artifact_if_present(&openspec, "moved", "plan.md").unwrap(),
        None
    );

    fs::remove_dir_all(openspec.join("changes/archive")).unwrap();

    assert_eq!(
        read_artifact_if_present(&openspec, "moved", "plan.md").unwrap(),
        None
    );
}

#[test]
fn a_missing_openspec_folder_is_a_read_error() {
    let tmp = tempfile::tempdir().unwrap();

    let read = read_artifact_if_present(&tmp.path().join("openspec"), "demo", "proposal.md");

    assert!(read.is_err(), "answered {read:?}");
}

#[test]
fn a_traversal_is_a_read_error() {
    let (tmp, openspec) = tree();
    fs::write(tmp.path().join("x.md"), "secret").unwrap();

    for (change, artifact) in [("demo", "../../../x.md"), ("../..", "x.md")] {
        let read = read_artifact_if_present(&openspec, change, artifact);
        assert!(read.is_err(), "{change:?} {artifact:?} answered {read:?}");
    }
}
