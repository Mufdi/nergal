use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};

use super::git::{file_diff_core, stage_core, unstage_core};
use super::viewed_files::{
    get_viewed_files_core, get_viewed_pr_files_core, set_file_viewed_core, set_pr_file_viewed_core,
};
use crate::ctl::fake_host::session_row;
use crate::db::{Database, SharedDb};

const DEFAULT_PREFIXES: &[(&str, &str)] = &[];
const MNEMONIC_PREFIXES: &[(&str, &str)] = &[("diff.mnemonicPrefix", "true")];

fn git(dir: &Path, args: &[&str]) {
    let out = std::process::Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}");
}

fn write(repo: &Path, file: &str, content: impl AsRef<[u8]>) {
    let path = repo.join(file);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, content).unwrap();
}

fn init_repo(root: &Path, config: &[(&str, &str)]) -> PathBuf {
    let repo = root.canonicalize().unwrap().join("repo");
    std::fs::create_dir_all(&repo).unwrap();
    git(&repo, &["init", "-q", "-b", "main"]);
    git(&repo, &["config", "user.name", "nergal-test"]);
    git(&repo, &["config", "user.email", "test@example.invalid"]);
    for (key, value) in config {
        git(&repo, &["config", key, value]);
    }
    write(&repo, "src/a.ts", "const x = 0;\n");
    write(&repo, "old.ts", "const old = 0;\n");
    write(&repo, "logo.png", b"\x89PNG\0zero");
    commit_all(&repo);
    repo
}

fn commit_all(repo: &Path) {
    git(repo, &["add", "-A"]);
    git(repo, &["commit", "-q", "-m", "change"]);
}

fn add_session(db: &SharedDb, session_id: &str) {
    db.lock()
        .unwrap()
        .create_session(&session_row(session_id, "w1", session_id))
        .unwrap();
}

fn seed(db: Database, repo: &Path) -> SharedDb {
    db.create_workspace("w1", "w1", &repo.to_string_lossy())
        .unwrap();
    let db: SharedDb = Arc::new(Mutex::new(db));
    add_session(&db, "s1");
    db
}

struct Fixture {
    _dir: tempfile::TempDir,
    repo: PathBuf,
    db: SharedDb,
}

fn fixture(config: &[(&str, &str)]) -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let repo = init_repo(dir.path(), config);
    let db = seed(Database::open_in_memory().unwrap(), &repo);
    Fixture {
        _dir: dir,
        repo,
        db,
    }
}

fn to_json<T: serde::Serialize>(value: &T) -> Value {
    serde_json::to_value(value).unwrap()
}

fn diff(db: &SharedDb, path: &str) -> Value {
    to_json(&file_diff_core(db, "s1", path).unwrap())
}

fn diff_text(db: &SharedDb, path: &str) -> String {
    diff(db, path)["diff_text"].as_str().unwrap().to_string()
}

fn mark_shown(db: &SharedDb, session_id: &str, path: &str) -> Value {
    let shown = to_json(&file_diff_core(db, session_id, path).unwrap());
    let text = shown["diff_text"].as_str().unwrap();
    to_json(&set_file_viewed_core(db, session_id, path, Some(text)).unwrap())
}

fn states(db: &SharedDb, session_id: &str, paths: &[&str]) -> Vec<Value> {
    let paths: Vec<String> = paths.iter().map(|path| path.to_string()).collect();
    let answers = to_json(&get_viewed_files_core(db, session_id, &paths).unwrap());
    answers.as_array().unwrap().clone()
}

fn answer_for<'a>(answers: &'a [Value], requested: &str) -> &'a Value {
    answers
        .iter()
        .find(|answer| answer["requested"] == requested)
        .unwrap_or_else(|| panic!("no answer for {requested} in {answers:?}"))
}

fn state(db: &SharedDb, path: &str) -> Value {
    answer_for(&states(db, "s1", &[path]), path).clone()
}

fn mark_pr(db: &SharedDb, number: u32, path: &str, text: &str) {
    set_pr_file_viewed_core(db, "w1", number, path, Some(text)).unwrap();
}

fn pr_state(db: &SharedDb, number: u32, path: &str, text: &str) -> Value {
    let files = json!([{ "path": path, "diff_text": text }]);
    let files: Vec<_> = serde_json::from_value(files).unwrap();
    let answers = to_json(&get_viewed_pr_files_core(db, "w1", number, &files).unwrap());
    answer_for(answers.as_array().unwrap(), path).clone()
}

fn assert_viewed(state: &Value) {
    assert!(state["marked"].is_string(), "no mark in {state}");
    assert_eq!(state["marked"], state["current"], "{state}");
}

fn assert_changed(state: &Value) {
    assert!(state["marked"].is_string(), "no mark in {state}");
    assert!(state["current"].is_string(), "no current diff in {state}");
    assert_ne!(state["marked"], state["current"], "{state}");
}

fn assert_no_state(state: &Value) {
    assert!(state["marked"].is_string(), "the mark must stay: {state}");
    assert!(state["current"].is_null(), "{state}");
}

fn count(db: &SharedDb, sql: &str) -> i64 {
    db.lock()
        .unwrap()
        .conn()
        .query_row(sql, [], |row| row.get(0))
        .unwrap()
}

fn marks_of_session(db: &SharedDb, session_id: &str) -> i64 {
    count(
        db,
        &format!("SELECT COUNT(*) FROM viewed_files WHERE session_id = '{session_id}'"),
    )
}

fn pr_marks(db: &SharedDb) -> i64 {
    count(db, "SELECT COUNT(*) FROM viewed_pr_files")
}

const PR_SECTION: &str = "diff --git a/a.ts b/a.ts\n@@ -1 +1 @@\n-const x = 0;\n+const x = 1;\n";

#[test]
fn marks_survive_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let repo = init_repo(dir.path(), DEFAULT_PREFIXES);
    let db_path = dir.path().join("nergal.db");
    write(&repo, "src/a.ts", "const x = 1;\n");
    {
        let db = seed(Database::open_at(&db_path).unwrap(), &repo);
        mark_shown(&db, "s1", "src/a.ts");
        mark_pr(&db, 12, "a.ts", PR_SECTION);
    }

    let db: SharedDb = Arc::new(Mutex::new(Database::open_at(&db_path).unwrap()));

    assert_viewed(&state(&db, "src/a.ts"));
    assert_viewed(&pr_state(&db, 12, "a.ts", PR_SECTION));
}

#[test]
fn marks_go_with_their_owner() {
    let f = fixture(DEFAULT_PREFIXES);
    add_session(&f.db, "s2");
    write(&f.repo, "src/a.ts", "const x = 1;\n");
    mark_shown(&f.db, "s1", "src/a.ts");
    mark_shown(&f.db, "s2", "src/a.ts");
    mark_pr(&f.db, 12, "a.ts", PR_SECTION);

    f.db.lock().unwrap().delete_session("s1").unwrap();

    assert_eq!(marks_of_session(&f.db, "s1"), 0);
    assert_eq!(marks_of_session(&f.db, "s2"), 1);
    assert_eq!(pr_marks(&f.db), 1);

    f.db.lock().unwrap().delete_workspace("w1").unwrap();

    assert_eq!(marks_of_session(&f.db, "s2"), 0);
    assert_eq!(pr_marks(&f.db), 0);
}

#[test]
fn the_diff_text_is_not_stored() {
    let dir = tempfile::tempdir().unwrap();
    let repo = init_repo(dir.path(), DEFAULT_PREFIXES);
    let db_dir = dir.path().join("db");
    std::fs::create_dir_all(&db_dir).unwrap();
    write(&repo, "src/a.ts", "secret_token_name\n");
    {
        let db = seed(Database::open_at(&db_dir.join("nergal.db")).unwrap(), &repo);
        let text = diff_text(&db, "src/a.ts");
        assert!(text.contains("+secret_token_name"), "{text}");
        mark_shown(&db, "s1", "src/a.ts");
        mark_pr(&db, 12, "a.ts", &text);
        assert_eq!(marks_of_session(&db, "s1"), 1);
        assert_eq!(pr_marks(&db), 1);
    }

    // The journal files are read too: the text must not reach any of them.
    for entry in std::fs::read_dir(&db_dir).unwrap() {
        let path = entry.unwrap().path();
        let bytes = std::fs::read(&path).unwrap();
        assert!(
            !bytes
                .windows(b"secret_token_name".len())
                .any(|window| window == b"secret_token_name"),
            "the diff text is in {}",
            path.display()
        );
    }
}

fn one_file_has_one_mark(config: &[(&str, &str)]) {
    let f = fixture(config);
    write(&f.repo, "src/a.ts", "const x = 1;\n");
    let absolute = f.repo.join("src/a.ts").to_string_lossy().into_owned();

    let saved = mark_shown(&f.db, "s1", "src/a.ts");
    assert_eq!(saved["requested"], "src/a.ts");
    assert_eq!(saved["path"], "src/a.ts");
    assert_viewed(&saved);

    let by_absolute = state(&f.db, &absolute);
    assert_eq!(by_absolute["requested"], absolute.as_str());
    assert_eq!(by_absolute["path"], "src/a.ts");
    assert_viewed(&by_absolute);

    mark_shown(&f.db, "s1", &absolute);
    assert_eq!(marks_of_session(&f.db, "s1"), 1);

    let removed = to_json(&set_file_viewed_core(&f.db, "s1", &absolute, None).unwrap());
    assert_eq!(removed["requested"], absolute.as_str());
    assert_eq!(removed["path"], "src/a.ts");
    assert!(removed["marked"].is_null(), "{removed}");
    assert!(state(&f.db, "src/a.ts")["marked"].is_null());
    assert_eq!(marks_of_session(&f.db, "s1"), 0);
}

#[test]
fn one_file_has_one_mark_by_relative_and_absolute_path() {
    one_file_has_one_mark(DEFAULT_PREFIXES);
}

#[test]
fn one_file_has_one_mark_with_mnemonic_prefixes() {
    one_file_has_one_mark(MNEMONIC_PREFIXES);
}

fn staging_keeps_the_mark(config: &[(&str, &str)]) {
    let f = fixture(config);
    write(&f.repo, "src/a.ts", "const x = 1;\n");
    write(&f.repo, "src/new.ts", "const y = 1;\n");
    let files = ["src/a.ts", "src/new.ts"];
    for file in files {
        mark_shown(&f.db, "s1", file);
    }
    let assert_both_viewed = || {
        for answer in states(&f.db, "s1", &files) {
            assert_viewed(&answer);
        }
    };
    assert_both_viewed();

    for file in files {
        stage_core(&f.db, "s1", Some(file), false).unwrap();
    }
    assert_both_viewed();

    for file in files {
        unstage_core(&f.db, "s1", Some(file), false).unwrap();
    }
    assert_both_viewed();
}

#[test]
fn staging_keeps_the_mark_of_a_modified_and_an_untracked_file() {
    staging_keeps_the_mark(DEFAULT_PREFIXES);
}

#[test]
fn staging_keeps_the_mark_with_mnemonic_prefixes() {
    staging_keeps_the_mark(MNEMONIC_PREFIXES);
}

#[test]
fn staging_keeps_the_mark_with_no_prefix() {
    staging_keeps_the_mark(&[("diff.noprefix", "true")]);
}

fn a_commit_is_not_a_change(config: &[(&str, &str)]) {
    let f = fixture(config);
    write(&f.repo, "src/a.ts", "const x = 1;\n");
    mark_shown(&f.db, "s1", "src/a.ts");

    commit_all(&f.repo);
    assert_no_state(&state(&f.db, "src/a.ts"));

    write(&f.repo, "src/a.ts", "const x = 2;\n");
    assert_changed(&state(&f.db, "src/a.ts"));

    std::fs::remove_file(f.repo.join("old.ts")).unwrap();
    mark_shown(&f.db, "s1", "old.ts");
    assert_viewed(&state(&f.db, "old.ts"));

    commit_all(&f.repo);
    assert_no_state(&state(&f.db, "old.ts"));
}

#[test]
fn a_commit_is_not_a_change_for_an_edited_and_a_deleted_file() {
    a_commit_is_not_a_change(DEFAULT_PREFIXES);
}

#[test]
fn a_commit_is_not_a_change_with_mnemonic_prefixes() {
    a_commit_is_not_a_change(MNEMONIC_PREFIXES);
}

fn a_replaced_binary_file_is_a_change(config: &[(&str, &str)]) {
    let f = fixture(config);
    write(&f.repo, "logo.png", b"\x89PNG\0one");
    let text = diff_text(&f.db, "logo.png");
    assert!(text.contains("Binary files"), "{text}");
    mark_shown(&f.db, "s1", "logo.png");
    assert_viewed(&state(&f.db, "logo.png"));

    write(&f.repo, "logo.png", b"\x89PNG\0two");

    assert_changed(&state(&f.db, "logo.png"));
}

#[test]
fn a_replaced_binary_file_is_a_change_from_a_modified_one() {
    a_replaced_binary_file_is_a_change(DEFAULT_PREFIXES);
}

#[test]
fn a_replaced_binary_file_is_a_change_with_mnemonic_prefixes() {
    a_replaced_binary_file_is_a_change(MNEMONIC_PREFIXES);
}

#[test]
fn each_requested_path_gets_its_answer_and_an_unmarked_one_reads_no_diff() {
    let f = fixture(DEFAULT_PREFIXES);
    write(&f.repo, "src/a.ts", "const x = 1;\n");
    write(&f.repo, "src/new.ts", "const y = 1;\n");
    mark_shown(&f.db, "s1", "src/a.ts");

    let answers = states(&f.db, "s1", &["src/new.ts", "src/a.ts"]);

    assert_eq!(answers.len(), 2);
    let unmarked = answer_for(&answers, "src/new.ts");
    assert_eq!(unmarked["path"], "src/new.ts");
    assert!(unmarked["marked"].is_null(), "{unmarked}");
    assert!(unmarked["current"].is_null(), "{unmarked}");
    assert_viewed(answer_for(&answers, "src/a.ts"));
}

#[test]
fn a_path_outside_the_working_directory_keeps_its_absolute_path() {
    let f = fixture(DEFAULT_PREFIXES);
    let outside = f.repo.parent().unwrap().join("outside.txt");
    std::fs::write(&outside, "out\n").unwrap();
    let outside = outside.to_string_lossy().into_owned();
    write(&f.repo, "src/a.ts", "const x = 1;\n");
    mark_shown(&f.db, "s1", "src/a.ts");
    mark_shown(&f.db, "s1", &outside);

    let answers = states(&f.db, "s1", &[&outside, "src/a.ts"]);

    let answer = answer_for(&answers, &outside);
    assert_eq!(answer["path"], outside.as_str());
    assert!(answer["marked"].is_string(), "{answer}");
    assert_viewed(answer_for(&answers, "src/a.ts"));
}

#[test]
fn the_diff_answer_carries_the_digest_that_a_mark_stores() {
    let f = fixture(MNEMONIC_PREFIXES);
    write(&f.repo, "src/a.ts", "const x = 1;\n");

    let shown = diff(&f.db, "src/a.ts");
    let saved = mark_shown(&f.db, "s1", "src/a.ts");

    assert!(shown["digest"].is_string(), "{shown}");
    assert_eq!(shown["digest"], saved["marked"]);
    let text = shown["diff_text"].as_str().unwrap();
    assert!(
        text.starts_with("diff --git a/src/a.ts b/src/a.ts"),
        "{text}"
    );
}

#[test]
fn the_diff_answer_says_when_a_tracked_file_has_no_changes() {
    let f = fixture(DEFAULT_PREFIXES);
    assert_eq!(diff(&f.db, "src/a.ts")["unchanged"], true);

    write(&f.repo, "src/a.ts", "const x = 1;\n");
    write(&f.repo, "src/new.ts", "const y = 1;\n");
    assert_eq!(diff(&f.db, "src/a.ts")["unchanged"], false);
    assert_eq!(diff(&f.db, "src/new.ts")["unchanged"], false);
}
