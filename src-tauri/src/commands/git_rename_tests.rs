use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};

use super::super::viewed_files::{get_viewed_files_core, set_file_viewed_core};
use super::*;
use crate::ctl::fake_host::session_row;
use crate::db::{Database, SharedDb};

const BODY: &str = "one\ntwo\nthree\nfour\nfive\nsix\nseven\neight\n";

fn git(dir: &Path, args: &[&str]) -> String {
    let out = std::process::Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

struct Repo {
    _dir: tempfile::TempDir,
    db: SharedDb,
    path: PathBuf,
}

impl Repo {
    fn with(files: &[&str]) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().canonicalize().unwrap().join("repo");
        std::fs::create_dir_all(&path).unwrap();
        git(&path, &["init", "-q", "-b", "main"]);
        git(&path, &["config", "user.name", "nergal-test"]);
        git(&path, &["config", "user.email", "test@example.invalid"]);
        let db: SharedDb = Arc::new(Mutex::new(Database::open_in_memory().unwrap()));
        {
            let db = db.lock().unwrap();
            db.create_workspace("W1", "W1", &path.to_string_lossy())
                .unwrap();
            db.create_session(&session_row("S1", "W1", "S1")).unwrap();
        }
        let repo = Self {
            _dir: dir,
            db,
            path,
        };
        for file in files {
            repo.write(file, BODY);
        }
        git(&repo.path, &["add", "."]);
        git(&repo.path, &["commit", "-q", "-m", "init"]);
        repo
    }

    fn write(&self, file: &str, content: &str) {
        let path = self.path.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, content).unwrap();
    }

    fn status(&self) -> Value {
        serde_json::to_value(git_status_core(&self.db, "S1").unwrap()).unwrap()
    }

    fn changed(&self) -> Value {
        serde_json::to_value(changed_files_core(&self.db, "S1").unwrap()).unwrap()
    }

    fn diff(&self, file: &str) -> Value {
        serde_json::to_value(file_diff_core(&self.db, "S1", file).unwrap()).unwrap()
    }

    fn mark(&self, file: &str) {
        let text = self.diff(file)["diff_text"].as_str().unwrap().to_string();
        set_file_viewed_core(&self.db, "S1", file, Some(&text)).unwrap();
    }

    fn is_viewed(&self, file: &str) -> bool {
        let states = get_viewed_files_core(&self.db, "S1", &[file.to_string()]).unwrap();
        states[0].marked.is_some() && states[0].marked == states[0].current
    }

    fn abs(&self, file: &str) -> String {
        self.path.join(file).to_string_lossy().into_owned()
    }
}

#[test]
fn an_untracked_folder_is_listed_as_its_files_and_a_nested_repository_is_left_out() {
    let repo = Repo::with(&["a.ts"]);
    repo.write("notes/deep/b.md", BODY);
    repo.write("trees/one/c.md", BODY);
    git(&repo.path.join("trees/one"), &["init", "-q"]);

    assert_eq!(
        repo.changed(),
        json!([{"path": repo.abs("notes/deep/b.md"), "status": "Create"}])
    );
}

#[test]
fn too_many_untracked_files_come_as_their_folder() {
    let repo = Repo::with(&["a.ts"]);
    for i in 0..501 {
        repo.write(&format!("deps/{i}.js"), "x");
    }
    repo.write("trees/one/c.md", BODY);
    git(&repo.path.join("trees/one"), &["init", "-q"]);
    repo.write("a.ts", "changed\n");

    assert_eq!(
        repo.changed(),
        json!([
            {"path": repo.abs("a.ts"), "status": "Edit"},
            {"path": repo.abs("deps/"), "status": "Create"},
        ])
    );
}

#[test]
fn a_staged_rename_is_one_entry_with_its_new_and_its_old_path() {
    for (old, new) in [
        ("src/old.ts", "src/new.ts"),
        ("a b.ts", "tab\there.ts"),
        ("quote\"d.ts", "año/ñandú.ts"),
        ("x -> y.ts", "line\nbreak.ts"),
    ] {
        let repo = Repo::with(&[old]);
        std::fs::create_dir_all(repo.path.join(new).parent().unwrap()).unwrap();
        git(&repo.path, &["mv", old, new]);

        assert_eq!(
            repo.status(),
            json!({
                "staged": [{"path": new, "status": "Rename", "old_path": old}],
                "unstaged": [],
                "untracked": [],
            })
        );
        assert_eq!(
            repo.changed(),
            json!([{"path": repo.abs(new), "status": "Rename", "old_path": repo.abs(old)}])
        );
    }
}

#[test]
fn every_list_gives_the_names_as_they_are_on_disk() {
    let names = ["tab\there.ts", "quote\"d.ts", "ñandú.ts"];
    let repo = Repo::with(&names);
    for name in names {
        repo.write(name, "changed\n");
    }
    repo.write("nuevo \"año\".ts", "x\n");
    git(&repo.path, &["add", "tab\there.ts"]);

    let status = repo.status();
    assert_eq!(
        status["staged"],
        json!([{"path": names[0], "status": "Edit"}])
    );
    assert_eq!(
        status["unstaged"],
        json!([
            {"path": names[1], "status": "Edit"},
            {"path": names[2], "status": "Edit"},
        ])
    );
    assert_eq!(status["untracked"], json!(["nuevo \"año\".ts"]));
    let changed = repo.changed();
    let paths: Vec<&str> = changed
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["path"].as_str().unwrap())
        .collect();
    for name in names.iter().chain(&["nuevo \"año\".ts"]) {
        assert!(paths.contains(&repo.abs(name).as_str()), "{paths:?}");
    }
}

#[test]
fn a_staged_copy_is_a_new_file() {
    let repo = Repo::with(&["a.ts"]);
    git(&repo.path, &["config", "diff.renames", "copies"]);
    git(&repo.path, &["config", "status.renames", "copies"]);
    repo.write("a.ts", &format!("{BODY}nine\n"));
    repo.write("copy.ts", BODY);
    git(&repo.path, &["add", "."]);

    assert_eq!(
        repo.status()["staged"],
        json!([
            {"path": "a.ts", "status": "Edit"},
            {"path": "copy.ts", "status": "Create"},
        ])
    );
    assert_eq!(repo.changed().as_array().unwrap().len(), 2);
    let text = repo.diff("copy.ts")["diff_text"].to_string();
    assert!(text.contains("new file mode"), "{text}");
}

#[test]
fn the_diff_of_a_staged_rename_shows_the_rename_and_takes_a_mark() {
    for (old, new) in [
        ("src/old.ts", "src/new.ts"),
        ("app/i.ts", "app/[id].ts"),
        ("ñ.ts", "año.ts"),
    ] {
        let repo = Repo::with(&[old, "app/d.ts"]);
        git(&repo.path, &["mv", old, new]);

        let shown = repo.diff(new);
        let text = shown["diff_text"].as_str().unwrap();
        assert!(
            text.contains(&format!("rename from {old}\nrename to {new}")),
            "{text}"
        );
        assert_eq!(text.matches("diff --git").count(), 1, "{text}");
        assert_eq!(shown["unchanged"], false);
        assert_eq!(repo.diff(&repo.abs(new))["diff_text"], shown["diff_text"]);

        repo.mark(new);
        assert!(repo.is_viewed(new));

        repo.write(new, &format!("{BODY}nine\n"));
        assert!(!repo.is_viewed(new));
        let text = repo.diff(new)["diff_text"].as_str().unwrap().to_string();
        assert!(
            text.contains("rename from") && text.contains("+nine"),
            "{text}"
        );
        assert!(!text.contains("+one"), "{text}");
    }
}

#[test]
fn a_renamed_file_that_is_then_rewritten_still_has_one_diff() {
    let repo = Repo::with(&["old.ts"]);
    git(&repo.path, &["mv", "old.ts", "new.ts"]);
    repo.write("new.ts", "nothing\nof\nthe\nrest\n");

    let text = repo.diff("new.ts")["diff_text"]
        .as_str()
        .unwrap()
        .to_string();
    assert_eq!(text.matches("diff --git").count(), 1, "{text}");
    assert!(text.contains("+nothing"), "{text}");
}

#[test]
fn unstaging_a_rename_leaves_nothing_of_it_in_the_index() {
    for absolute in [false, true] {
        let repo = Repo::with(&["old.ts"]);
        git(&repo.path, &["mv", "old.ts", "new.ts"]);
        let path = if absolute {
            repo.abs("new.ts")
        } else {
            "new.ts".to_string()
        };

        unstage_core(&repo.db, "S1", Some(&path), false).unwrap();

        assert_eq!(
            repo.status(),
            json!({
                "staged": [],
                "unstaged": [{"path": "old.ts", "status": "Delete"}],
                "untracked": ["new.ts"],
            })
        );

        stage_core(&repo.db, "S1", Some("new.ts"), false).unwrap();
        stage_core(&repo.db, "S1", Some("old.ts"), false).unwrap();
        assert_eq!(repo.status()["staged"][0]["status"], "Rename");
    }
}

#[test]
fn staging_and_unstaging_read_a_path_with_brackets_as_written() {
    let repo = Repo::with(&["app/[id].ts", "app/i.ts"]);
    repo.write("app/[id].ts", "x\n");
    repo.write("app/i.ts", "x\n");

    stage_core(&repo.db, "S1", Some("app/[id].ts"), false).unwrap();
    assert_eq!(
        repo.status()["staged"],
        json!([{"path": "app/[id].ts", "status": "Edit"}])
    );

    stage_core(&repo.db, "S1", None, true).unwrap();
    unstage_core(&repo.db, "S1", Some("app/[id].ts"), false).unwrap();
    assert_eq!(
        repo.status()["staged"],
        json!([{"path": "app/i.ts", "status": "Edit"}])
    );
}

#[test]
fn a_rename_that_is_not_staged_lists_each_side_so_that_both_can_be_staged() {
    let repo = Repo::with(&["old.ts"]);
    std::fs::rename(repo.path.join("old.ts"), repo.path.join("new.ts")).unwrap();
    git(&repo.path, &["add", "-N", "new.ts"]);

    assert_eq!(
        repo.status()["unstaged"],
        json!([
            {"path": "new.ts", "status": "Create"},
            {"path": "old.ts", "status": "Delete"},
        ])
    );
}

#[test]
fn committing_a_staged_rename_commits_both_sides() {
    let repo = Repo::with(&["old.ts"]);
    git(&repo.path, &["mv", "old.ts", "new.ts"]);

    git_commit_blocking(&repo.db, "S1".into(), "rename".into()).unwrap();

    assert_eq!(git(&repo.path, &["ls-files"]), "new.ts");
    assert_eq!(git(&repo.path, &["status", "--porcelain"]), "");
}

#[test]
fn the_diff_of_a_commit_has_no_digest() {
    let repo = Repo::with(&["a.ts"]);
    let scope = serde_json::from_value(json!({"kind": "session", "sessionId": "S1"})).unwrap();

    let hash = git(&repo.path, &["rev-parse", "HEAD"]);

    let answer =
        super::super::branches::commit_file_diff_core(&repo.db, &scope, &hash, "a.ts").unwrap();

    assert!(answer.diff_text.contains("+one"));
    let answer = serde_json::to_value(answer).unwrap();
    assert!(answer.get("digest").is_none_or(Value::is_null), "{answer}");
}
