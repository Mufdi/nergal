use std::path::{Path, PathBuf};

use super::*;

fn base() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let base = dir.path().canonicalize().unwrap();
    (dir, base)
}

fn base_with(content: &[u8]) -> (tempfile::TempDir, PathBuf) {
    let (dir, base) = base();
    std::fs::write(base.join("foo.ts"), content).unwrap();
    (dir, base)
}

fn save(root: &Path, content: &str, expected: Option<&str>) -> Result<SaveOutcome, String> {
    save_if_unchanged(root, "foo.ts", content, expected, None)
}

fn bytes(path: &Path) -> Option<Vec<u8>> {
    std::fs::read(path).ok()
}

fn names(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

fn changed(disk: &str) -> SaveOutcome {
    SaveOutcome::Changed {
        disk: disk.to_string(),
    }
}

#[test]
fn a_save_over_the_expected_text_writes_the_new_text() {
    let large = "x".repeat(WRITE_LIMIT_BYTES + 1);
    let cases = [
        ("plain", "A", "A EDITX"),
        ("shorter", "a long first version\n", "b"),
        ("emptied", "A", ""),
        ("from_empty", "", "A"),
        ("over_the_ctl_size_limit", "A", large.as_str()),
    ];

    for (case, old, new) in cases {
        let (_dir, base) = base_with(old.as_bytes());

        let outcome = save(&base, new, Some(old));

        assert_eq!(outcome, Ok(SaveOutcome::Written), "{case}");
        assert!(
            bytes(&base.join("foo.ts")).as_deref() == Some(new.as_bytes()),
            "{case}: the file does not hold the new text"
        );
        assert_eq!(names(&base), ["foo.ts"], "{case}");
    }
}

#[test]
fn windows_line_endings_survive_a_save() {
    let (_dir, base) = base_with(b"a\r\nb\r\n");

    let outcome = save(&base, "aX\r\nb\r\n", Some("a\r\nb\r\n"));

    assert_eq!(outcome, Ok(SaveOutcome::Written));
    assert_eq!(bytes(&base.join("foo.ts")), Some(b"aX\r\nb\r\n".to_vec()));
}

#[test]
fn an_agent_changed_the_file_under_the_edit() {
    let cases = [
        ("other_text", "B", "A"),
        ("line_endings_only", "A\r\n", "A\n"),
        ("trailing_newline_only", "A\n", "A"),
        ("emptied_on_disk", "", "A"),
    ];

    for (case, disk, expected) in cases {
        let (_dir, base) = base_with(disk.as_bytes());

        let outcome = save(&base, "A EDITX", Some(expected));

        assert_eq!(outcome, Ok(changed(disk)), "{case}");
        assert_eq!(
            bytes(&base.join("foo.ts")),
            Some(disk.as_bytes().to_vec()),
            "{case}"
        );
        assert_eq!(names(&base), ["foo.ts"], "{case}");
    }
}

#[test]
fn a_deleted_file_is_not_created_again_by_itself() {
    for (case, path) in [("file_gone", "foo.ts"), ("folder_gone", "gone/foo.ts")] {
        let (_dir, base) = base();

        let outcome = save_if_unchanged(&base, path, "A EDITX", Some("A"), None);

        assert_eq!(outcome, Ok(SaveOutcome::Missing), "{case}");
        assert!(names(&base).is_empty(), "{case}: {:?}", names(&base));
    }
}

#[test]
fn keep_mine_creates_a_deleted_file() {
    let (_dir, base) = base();

    let outcome = save(&base, "A EDITX", None);

    assert_eq!(outcome, Ok(SaveOutcome::Written));
    assert_eq!(bytes(&base.join("foo.ts")), Some(b"A EDITX".to_vec()));
    assert_eq!(names(&base), ["foo.ts"]);
}

#[test]
fn a_deleted_file_that_came_back() {
    let (_dir, base) = base_with(b"C");

    let outcome = save(&base, "A EDITX", None);

    assert_eq!(outcome, Ok(changed("C")));
    assert_eq!(bytes(&base.join("foo.ts")), Some(b"C".to_vec()));
}

#[test]
fn keep_mine_fails_when_the_folder_of_the_deleted_file_is_gone() {
    let (_dir, base) = base();

    let result = save_if_unchanged(&base, "gone/foo.ts", "A EDITX", None, None);

    assert!(result.is_err(), "{result:?}");
    assert!(names(&base).is_empty(), "{:?}", names(&base));
}

#[test]
fn a_file_that_is_not_utf8_makes_the_save_fail() {
    let binary: &[u8] = &[0, 159, 146, 150];

    for expected in [Some("A"), None] {
        let (_dir, base) = base_with(binary);

        let result = save(&base, "A EDITX", expected);

        assert!(result.is_err(), "{expected:?}: {result:?}");
        assert_eq!(bytes(&base.join("foo.ts")), Some(binary.to_vec()));
        assert_eq!(names(&base), ["foo.ts"]);
    }
}

#[test]
fn a_path_outside_the_root_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let top = dir.path().canonicalize().unwrap();
    let root = top.join("root");
    std::fs::create_dir(&root).unwrap();
    let outside = top.join("outside.ts");
    std::fs::write(&outside, "A").unwrap();

    let mut paths = vec![
        "../outside.ts".to_string(),
        outside.to_string_lossy().into_owned(),
    ];
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&outside, root.join("link.ts")).unwrap();
        paths.push("link.ts".to_string());
    }

    for path in paths {
        for expected in [Some("A"), None] {
            let result = save_if_unchanged(&root, &path, "A EDITX", expected, None);

            assert!(result.is_err(), "{path} {expected:?}: {result:?}");
            assert_eq!(bytes(&outside), Some(b"A".to_vec()), "{path}");
        }
    }
}

#[test]
fn the_outcome_reaches_the_window_as_a_tagged_status() {
    let cases = [
        (
            SaveOutcome::Written,
            serde_json::json!({ "status": "written" }),
        ),
        (
            changed("B"),
            serde_json::json!({ "status": "changed", "disk": "B" }),
        ),
        (
            SaveOutcome::Missing,
            serde_json::json!({ "status": "missing" }),
        ),
    ];

    for (outcome, wire) in cases {
        assert_eq!(serde_json::to_value(&outcome).unwrap(), wire);
    }
}

#[cfg(unix)]
mod unix {
    use std::os::unix::fs::{PermissionsExt, symlink};

    use super::*;

    fn set_mode(path: &Path, mode: u32) {
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
    }

    fn mode_of(path: &Path) -> u32 {
        std::fs::metadata(path).unwrap().permissions().mode() & 0o7777
    }

    // Root ignores permission bits, so the refusal under test cannot happen.
    fn is_root() -> bool {
        // SAFETY: `geteuid` takes no arguments and cannot fail.
        unsafe { libc::geteuid() == 0 }
    }

    #[test]
    fn a_failed_save_keeps_the_text_on_screen() {
        if is_root() {
            return;
        }
        let (_dir, base) = base_with(b"A");
        let file = base.join("foo.ts");
        set_mode(&file, 0o444);

        let refused = save(&base, "A EDITX", Some("A"));

        assert!(refused.is_err(), "{refused:?}");
        assert_eq!(bytes(&file), Some(b"A".to_vec()));
        assert_eq!(mode_of(&file), 0o444);
        assert_eq!(names(&base), ["foo.ts"]);

        set_mode(&file, 0o644);
        assert_eq!(save(&base, "A EDITX", Some("A")), Ok(SaveOutcome::Written));
        assert_eq!(bytes(&file), Some(b"A EDITX".to_vec()));
    }

    #[test]
    fn a_folder_that_takes_no_new_file_fails_the_save_and_keeps_the_old_content() {
        if is_root() {
            return;
        }
        let (_dir, base) = base();
        let folder = base.join("sealed");
        std::fs::create_dir(&folder).unwrap();
        std::fs::write(folder.join("foo.ts"), "A").unwrap();
        set_mode(&folder, 0o555);

        let result = save_if_unchanged(&base, "sealed/foo.ts", "A EDITX", Some("A"), None);

        set_mode(&folder, 0o755);
        assert!(result.is_err(), "{result:?}");
        assert_eq!(bytes(&folder.join("foo.ts")), Some(b"A".to_vec()));
        assert_eq!(names(&folder), ["foo.ts"]);
    }

    #[test]
    fn a_save_keeps_the_permissions_of_the_file() {
        for mode in [0o600, 0o640, 0o755] {
            let (_dir, base) = base_with(b"A");
            let file = base.join("foo.ts");
            set_mode(&file, mode);

            let outcome = save(&base, "A EDITX", Some("A"));

            assert_eq!(outcome, Ok(SaveOutcome::Written), "{mode:o}");
            assert_eq!(bytes(&file), Some(b"A EDITX".to_vec()), "{mode:o}");
            assert_eq!(mode_of(&file), mode, "{mode:o}");
        }
    }

    #[test]
    fn a_save_writes_through_a_symlink_and_the_link_stays() {
        let (_dir, base) = base();
        std::fs::write(base.join("real.ts"), "A").unwrap();
        symlink("real.ts", base.join("foo.ts")).unwrap();

        let outcome = save(&base, "A EDITX", Some("A"));

        assert_eq!(outcome, Ok(SaveOutcome::Written));
        assert_eq!(bytes(&base.join("real.ts")), Some(b"A EDITX".to_vec()));
        assert_eq!(
            std::fs::read_link(base.join("foo.ts")).ok(),
            Some(PathBuf::from("real.ts"))
        );
        assert_eq!(names(&base), ["foo.ts", "real.ts"]);
    }

    #[test]
    fn a_dangling_symlink_that_ends_outside_the_root_is_refused() {
        for case in ["relative", "absolute", "chain_of_two"] {
            let dir = tempfile::tempdir().unwrap();
            let top = dir.path().canonicalize().unwrap();
            let root = top.join("root");
            std::fs::create_dir(&root).unwrap();
            let link = root.join("foo.ts");
            match case {
                "relative" => symlink("../gone.ts", &link).unwrap(),
                "absolute" => symlink(top.join("gone.ts"), &link).unwrap(),
                _ => {
                    symlink("second.ts", &link).unwrap();
                    symlink("../gone.ts", root.join("second.ts")).unwrap();
                }
            }

            let keep_mine = save(&root, "A EDITX", None);
            let by_itself = save(&root, "A EDITX", Some("A"));

            assert!(keep_mine.is_err(), "{case}: {keep_mine:?}");
            assert_ne!(by_itself, Ok(SaveOutcome::Written), "{case}");
            assert_eq!(names(&top), ["root"], "{case}");
            assert!(std::fs::read_link(&link).is_ok(), "{case}");
        }
    }

    #[test]
    fn a_dangling_symlink_counts_as_a_deleted_file_and_keep_mine_writes_through_it() {
        let (_dir, base) = base();
        symlink("later.ts", base.join("foo.ts")).unwrap();

        let by_itself = save(&base, "A EDITX", Some("A"));

        assert_eq!(by_itself, Ok(SaveOutcome::Missing));
        assert_eq!(names(&base), ["foo.ts"]);

        let keep_mine = save(&base, "A EDITX", None);

        assert_eq!(keep_mine, Ok(SaveOutcome::Written));
        assert_eq!(bytes(&base.join("later.ts")), Some(b"A EDITX".to_vec()));
        assert_eq!(
            std::fs::read_link(base.join("foo.ts")).ok(),
            Some(PathBuf::from("later.ts"))
        );
    }
}
