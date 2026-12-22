use std::path::{Path, PathBuf};

use super::*;

const DAY_MS: i64 = 86_400_000;
const NOW: i64 = 1_800_000_000_000;

/// The folder does not exist yet, as on the first copy of an install.
fn folder() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().canonicalize().unwrap().join("recovery");
    (dir, folder)
}

fn copy(folder: &Path, original: &str, content: &str, announced: bool, now_ms: i64) -> PathBuf {
    write_copy(folder, original, content, announced, now_ms).unwrap()
}

fn text(path: &Path) -> Option<String> {
    std::fs::read_to_string(path).ok()
}

fn announced_at(folder: &Path, now_ms: i64) -> Vec<String> {
    let mut paths: Vec<String> = take_notices(folder, now_ms)
        .unwrap()
        .into_iter()
        .map(|notice| notice.path)
        .collect();
    paths.sort();
    paths
}

#[test]
fn a_copy_holds_the_exact_text() {
    for content in ["A EDITX", "", "a\r\nb\r\n", "no newline \u{e9}\u{1F600}\0"] {
        let (_dir, folder) = folder();

        let path = copy(&folder, "/work/proj/foo.ts", content, false, NOW);

        assert_eq!(text(&path).as_deref(), Some(content), "{content:?}");
    }
}

#[cfg(unix)]
#[test]
fn a_copy_is_readable_only_by_the_user() {
    use std::os::unix::fs::PermissionsExt;
    let (_dir, folder) = folder();

    let path = copy(&folder, "/work/proj/.env", "A", false, NOW);

    let mode = std::fs::metadata(&path).map(|m| m.permissions().mode() & 0o7777);
    assert_eq!(mode.ok(), Some(0o600));
}

#[test]
fn a_copy_never_replaces_an_earlier_copy_of_the_same_file() {
    let (_dir, folder) = folder();

    let first = copy(&folder, "/work/proj/foo.ts", "first", false, NOW);
    let second = copy(&folder, "/work/proj/foo.ts", "second", false, NOW);

    assert_ne!(first, second);
    assert_eq!(text(&first).as_deref(), Some("first"));
    assert_eq!(text(&second).as_deref(), Some("second"));
    assert_eq!(
        announced_at(&folder, NOW),
        ["/work/proj/foo.ts", "/work/proj/foo.ts"]
    );
}

#[test]
fn copies_written_at_the_same_time_are_all_indexed() {
    let (_dir, folder) = folder();
    let originals: Vec<String> = (10..26).map(|n| format!("/work/proj/{n}.ts")).collect();

    std::thread::scope(|scope| {
        for original in &originals {
            scope.spawn(|| copy(&folder, original, original, false, NOW));
        }
    });

    assert_eq!(announced_at(&folder, NOW), originals);
}

#[test]
fn a_copy_the_window_never_announced_is_returned_once() {
    let (_dir, folder) = folder();
    copy(&folder, "/work/proj/told.ts", "T", true, NOW);
    let untold = copy(&folder, "/work/proj/foo.ts", "A EDITX", false, NOW);

    assert_eq!(announced_at(&folder, NOW + 1), ["/work/proj/foo.ts"]);
    assert!(announced_at(&folder, NOW + 2).is_empty());
    assert_eq!(text(&untold).as_deref(), Some("A EDITX"));
}

#[test]
fn a_hostile_original_name_stays_inside_the_folder() {
    let long = format!("/work/{}.ts", "a".repeat(1000));
    let long_multibyte = format!("/work/{}", "\u{e9}".repeat(400));
    let originals = [
        "../../escape.ts",
        "/abs/../../escape.ts",
        "..",
        "a/b/c.ts",
        "C:\\work\\foo.ts",
        "/work/",
        long.as_str(),
        long_multibyte.as_str(),
    ];

    for original in originals {
        let (_dir, folder) = folder();

        let written = write_copy(&folder, original, "A", false, NOW);

        let real = written.and_then(|path| path.canonicalize().map_err(|e| e.to_string()));
        assert!(
            real.as_ref().is_ok_and(|path| path.starts_with(&folder)),
            "{original}: {real:?}"
        );
        assert_eq!(announced_at(&folder, NOW), [original]);
    }
}

#[test]
fn a_copy_that_cannot_be_written_is_an_error() {
    let (_dir, folder) = folder();
    std::fs::write(&folder, "a file where the folder should be").unwrap();

    let result = write_copy(&folder, "/work/proj/foo.ts", "A EDITX", false, NOW);

    assert!(result.is_err(), "{result:?}");
}

#[test]
fn an_old_copy_the_user_never_saw_is_kept() {
    let (_dir, folder) = folder();
    let seen = copy(&folder, "/work/seen.ts", "S", false, NOW - 40 * DAY_MS);
    assert_eq!(announced_at(&folder, NOW - 5 * DAY_MS), ["/work/seen.ts"]);
    let unseen = copy(&folder, "/work/unseen.ts", "U", false, NOW - 40 * DAY_MS);

    let first_launch = announced_at(&folder, NOW);
    assert_eq!(first_launch, ["/work/unseen.ts"]);
    assert_eq!(text(&seen).as_deref(), Some("S"));
    assert_eq!(text(&unseen).as_deref(), Some("U"));

    let second_launch = announced_at(&folder, NOW + 1);
    assert!(second_launch.is_empty(), "{second_launch:?}");
    assert_eq!(text(&seen).as_deref(), Some("S"));
    assert_eq!(text(&unseen).as_deref(), Some("U"));
}

#[test]
fn a_copy_is_deleted_only_more_than_thirty_days_after_it_was_announced() {
    for (days, kept) in [(29, true), (30, true), (31, false)] {
        let (_dir, folder) = folder();
        let by_window = copy(&folder, "/work/a.ts", "A", true, NOW - days * DAY_MS);
        let by_launch = copy(&folder, "/work/b.ts", "B", false, NOW - 90 * DAY_MS);
        announced_at(&folder, NOW - days * DAY_MS);
        assert!(by_window.is_file() && by_launch.is_file(), "{days} days");

        announced_at(&folder, NOW);

        assert_eq!(by_window.is_file(), kept, "{days} days, by the window");
        assert_eq!(by_launch.is_file(), kept, "{days} days, by a launch");
    }
}

#[test]
fn a_copy_that_disappeared_does_not_lose_the_others() {
    let (_dir, folder) = folder();
    let gone = copy(&folder, "/work/gone.ts", "G", false, NOW);
    let kept = copy(&folder, "/work/kept.ts", "K", false, NOW);
    assert!(std::fs::remove_file(&gone).is_ok(), "no copy at {gone:?}");

    let notices = announced_at(&folder, NOW + 1);

    assert!(
        notices.contains(&"/work/kept.ts".to_string()),
        "{notices:?}"
    );
    assert_eq!(text(&kept).as_deref(), Some("K"));
}

#[test]
fn a_corrupt_index_loses_no_copy_and_later_copies_are_still_announced() {
    let (_dir, folder) = folder();
    let old = copy(&folder, "/work/old.ts", "O", true, NOW - 90 * DAY_MS);
    // The index format is private, so every file that is not the copy is damaged.
    for entry in std::fs::read_dir(&folder).into_iter().flatten().flatten() {
        if entry.path() != old {
            std::fs::write(entry.path(), b"{not an index \xff").unwrap();
        }
    }

    let new = copy(&folder, "/work/new.ts", "N", false, NOW);
    let notices = announced_at(&folder, NOW + 1);

    assert_eq!(notices, ["/work/new.ts"]);
    assert_eq!(text(&old).as_deref(), Some("O"));
    assert_eq!(text(&new).as_deref(), Some("N"));
}
