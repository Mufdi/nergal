use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use super::*;
use crate::agents::claude_code::conversation::project_dir_name;
use crate::ctl::fake_host::session_row;
use crate::db::{Database, SharedDb};

fn note(path: PathBuf) -> PathBuf {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, "the invoice is here\n").unwrap();
    path
}

fn transcript(transcripts: &Path, cwd: &Path) -> PathBuf {
    note(transcripts.join(project_dir_name(cwd)).join("c.jsonl"))
}

fn hits(db: &SharedDb, transcripts: &Path) -> Vec<String> {
    let context = build_search_context(db, None, None, transcripts.to_path_buf(), None).unwrap();
    let query = serde_json::from_value(serde_json::json!({
        "text": "invoice",
        "scopes": [{"kind": "all"}],
    }))
    .unwrap();
    let mut paths: Vec<String> = crate::search::SearchEngine::search(&query, &context)
        .unwrap()
        .into_iter()
        .map(|hit| hit.path)
        .collect();
    paths.sort();
    paths
}

fn db_with(workspaces: &[(&str, &Path)]) -> SharedDb {
    let db: SharedDb = Arc::new(Mutex::new(Database::open_in_memory().unwrap()));
    for (id, repo) in workspaces {
        db.lock()
            .unwrap()
            .create_workspace(id, id, &repo.to_string_lossy())
            .unwrap();
    }
    db
}

#[test]
fn search_finds_nothing_from_an_archived_workspace() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let (first, second) = (root.join("w1"), root.join("w2"));
    let worktree = root.join("s1-worktree");
    let transcripts = root.join("projects");
    for folder in [&first, &second, &worktree] {
        std::fs::create_dir_all(folder).unwrap();
    }
    note(first.join("bill.txt"));
    transcript(&transcripts, &first);
    transcript(&transcripts, &worktree);
    let visible = transcript(&transcripts, &second);
    let db = db_with(&[("w1", &first), ("w2", &second)]);
    {
        let db = db.lock().unwrap();
        let mut row = session_row("s1", "w1", "s1");
        row.worktree_path = Some(worktree);
        db.create_session(&row).unwrap();
        db.set_workspace_archived("w1", true).unwrap();
    }

    assert_eq!(hits(&db, &transcripts), [visible.to_string_lossy()]);
}

#[cfg(unix)]
#[test]
fn a_symlinked_archived_folder_denies_the_transcripts_of_both_of_its_paths() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let (real, link) = (root.join("real"), root.join("link"));
    std::fs::create_dir_all(&real).unwrap();
    std::os::unix::fs::symlink(&real, &link).unwrap();
    let transcripts = root.join("projects");
    transcript(&transcripts, &real);
    transcript(&transcripts, &link);
    let db = db_with(&[("w1", &link)]);
    db.lock()
        .unwrap()
        .set_workspace_archived("w1", true)
        .unwrap();

    assert_eq!(hits(&db, &transcripts), Vec::<String>::new());
}

#[test]
fn a_visible_workspace_that_contains_the_archived_folder_still_finds_its_files() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let inner = root.join("outer/inner");
    let file = note(inner.join("bill.txt"));
    let db = db_with(&[("w1", &inner), ("w2", &root.join("outer"))]);
    db.lock()
        .unwrap()
        .set_workspace_archived("w1", true)
        .unwrap();

    assert_eq!(hits(&db, &root.join("projects")), [file.to_string_lossy()]);
}
