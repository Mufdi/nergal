use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::*;
use crate::ctl::fake_host::session_row;
use crate::db::{Database, SharedDb};

fn db_with_session(repo: &Path, worktree: Option<&Path>) -> SharedDb {
    let db: SharedDb = Arc::new(Mutex::new(Database::open_in_memory().unwrap()));
    {
        let db = db.lock().unwrap();
        db.create_workspace("W1", "W1", &repo.to_string_lossy())
            .unwrap();
        let mut row = session_row("S1", "W1", "S1");
        row.worktree_path = worktree.map(Path::to_path_buf);
        db.create_session(&row).unwrap();
    }
    db
}

fn root() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    (dir, root)
}

#[test]
fn resolve_session_root_prefers_the_worktree_and_falls_back_to_the_repo() {
    let (_dir, base) = root();
    let repo = base.join("repo");
    let worktree = base.join("wt");
    std::fs::create_dir_all(&repo).unwrap();
    std::fs::create_dir_all(&worktree).unwrap();

    let with_worktree = db_with_session(&repo, Some(&worktree));
    let without = db_with_session(&repo, None);

    assert_eq!(
        resolve_session_root(&with_worktree, "S1").unwrap(),
        worktree
    );
    assert_eq!(resolve_session_root(&without, "S1").unwrap(), repo);
}

#[test]
fn resolve_session_root_holds_no_db_lock_after_it_returns() {
    let (_dir, base) = root();
    let db = db_with_session(&base, None);

    let resolved = resolve_session_root(&db, "S1").unwrap();
    let walker_db = db.clone();
    let walk = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(300));
        drop(walker_db);
    });
    let started = Instant::now();
    let guard = db.lock().unwrap();

    assert!(started.elapsed() < Duration::from_millis(250));
    drop(guard);
    walk.join().unwrap();
    assert_eq!(resolved, base);
}

#[test]
fn read_file_core_pages_a_text_file() {
    let (_dir, base) = root();
    std::fs::write(base.join("big.txt"), "a".repeat(1_500_000)).unwrap();

    let first = read_file_core(&base, "big.txt", 0, 1_048_576).unwrap();
    let second = read_file_core(&base, "big.txt", first.next_offset.unwrap(), 1_048_576).unwrap();

    assert!(first.truncated);
    assert_eq!(first.content.len(), 1_048_576);
    assert_eq!(first.next_offset, Some(1_048_576));
    assert!(!second.truncated);
    assert_eq!(second.content.len(), 1_500_000 - 1_048_576);
    assert_eq!(second.next_offset, None);
}

#[test]
fn large_file_is_paged_without_loading_it() {
    let (_dir, base) = root();
    let sparse = std::fs::File::create(base.join("sparse.bin")).unwrap();
    sparse.set_len(3 * 1024 * 1024 * 1024).unwrap();

    let started = Instant::now();
    let chunk = read_file_core(&base, "sparse.bin", 0, 1_048_576);

    assert!(started.elapsed() < Duration::from_secs(1));
    assert!(chunk.is_ok() || chunk.unwrap_err().contains("not_text"));
}

#[test]
fn binary_file() {
    let (_dir, base) = root();
    std::fs::write(base.join("blob.bin"), [0u8, 159, 146, 150, 0]).unwrap();

    let err = read_file_core(&base, "blob.bin", 0, 1_048_576).unwrap_err();

    assert!(err.contains("not_text") || err.contains("binary"), "{err}");
}

#[test]
fn write_too_large() {
    let (_dir, base) = root();
    std::fs::write(base.join("keep.txt"), "kept").unwrap();

    let err = write_file_core(&base, "keep.txt", &"x".repeat(3 * 1024 * 1024)).unwrap_err();

    assert!(
        err.contains("too_large") || err.contains("too large"),
        "{err}"
    );
    assert_eq!(
        std::fs::read_to_string(base.join("keep.txt")).unwrap(),
        "kept"
    );
}

#[test]
fn list_directory_core_returns_relative_entries() {
    let (_dir, base) = root();
    std::fs::create_dir_all(base.join("src")).unwrap();
    std::fs::write(base.join("src/a.rs"), "x").unwrap();

    let entries = list_directory_core(&base, "src").unwrap();

    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].name, "a.rs");
}

#[test]
fn search_files_core_skips_node_modules() {
    let (_dir, base) = root();
    std::fs::create_dir_all(base.join("src")).unwrap();
    std::fs::create_dir_all(base.join("node_modules/pkg")).unwrap();
    std::fs::write(base.join("src/Button.tsx"), "x").unwrap();
    std::fs::write(base.join("src/button.md"), "x").unwrap();
    std::fs::write(base.join("node_modules/pkg/button.js"), "x").unwrap();

    let hits = search_files_core(&base, "button").unwrap();

    let paths: Vec<_> = hits.iter().map(|hit| hit.path.clone()).collect();
    assert!(paths.iter().any(|p| p.ends_with("Button.tsx")), "{paths:?}");
    assert!(paths.iter().any(|p| p.ends_with("button.md")), "{paths:?}");
    assert!(
        !paths.iter().any(|p| p.contains("node_modules")),
        "{paths:?}"
    );
}

#[test]
fn webview_commands_keep_their_behavior() {
    let (_dir, base) = root();
    std::fs::create_dir_all(base.join(".git/info")).unwrap();

    write_file_core(&base, ".git/info/exclude", "target\n").unwrap();
    write_file_core(&base, ".env.local", "A=1\n").unwrap();
    let confined = crate::ctl::confine::resolve_confined_with(
        &[],
        &crate::ctl::confine::ConfinementDirs {
            home: base.join("home"),
            config_dir: base.join("home/.config/nergal"),
            data_dir: base.join("home/.local/share/nergal"),
            ipc_dir: base.join("ipc"),
        },
        &base,
        ".git/info/exclude",
        crate::ctl::confine::Mode::Write,
        None,
    );

    assert_eq!(
        std::fs::read_to_string(base.join(".git/info/exclude")).unwrap(),
        "target\n"
    );
    assert_eq!(
        std::fs::read_to_string(base.join(".env.local")).unwrap(),
        "A=1\n"
    );
    assert_eq!(confined.unwrap_err().reason, "path_denied");
}

#[test]
fn the_extra_rule_does_not_reach_the_webview() {
    let (_dir, base) = root();
    let target = base.join("elsewhere");
    std::fs::create_dir_all(&target).unwrap();

    let written = write_file_core(&base, "elsewhere/new.txt", "ok").unwrap();

    assert!(Path::new(&written).ends_with("new.txt"), "{written}");
}

#[test]
fn vault_subdirectory_outside_the_vault() {
    for bad in ["/etc/ssh", "~/x", "../x", "a/../../x"] {
        assert!(validate_vault_subdir(bad).is_err(), "{bad}");
    }
    assert!(validate_vault_subdir("notes/daily").is_ok());
}

#[test]
fn open_a_file_in_an_available_editor() {
    let (_dir, base) = root();
    let file = base.join("a.txt");
    std::fs::write(&file, "x").unwrap();
    let spawned: Mutex<Vec<(String, PathBuf, Option<PathBuf>)>> = Mutex::new(Vec::new());

    open_in_editor_core(
        &base,
        "code",
        Some(&file),
        &|command| Some(command.to_string()),
        &|command, cwd, file| {
            spawned.lock().unwrap().push((
                command.to_string(),
                cwd.to_path_buf(),
                file.map(Path::to_path_buf),
            ));
            Ok(())
        },
    )
    .unwrap();

    let calls = spawned.lock().unwrap();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].1, base);
    assert_eq!(calls[0].2.as_deref(), Some(file.as_path()));
}

#[test]
fn open_in_an_unknown_editor() {
    let (_dir, base) = root();
    let spawned = Mutex::new(0);

    let err = open_in_editor_core(
        &base,
        "rm",
        None,
        &|_| Some("rm".to_string()),
        &|_, _, _| {
            *spawned.lock().unwrap() += 1;
            Ok(())
        },
    )
    .unwrap_err();

    assert!(
        err.contains("unknown_editor") || err.contains("unknown editor"),
        "{err}"
    );
    assert_eq!(*spawned.lock().unwrap(), 0);
}
