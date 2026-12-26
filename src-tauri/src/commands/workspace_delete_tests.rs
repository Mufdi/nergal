use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use super::*;
use crate::ctl::fake_host::session_row;
use crate::db::Database;
use crate::worktree::loss::{WorktreeRisk, worktree_risks};

fn git(dir: &Path, args: &[&str]) -> String {
    let out = std::process::Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
        .args(["-c", "protocol.file.allow=always"])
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

fn write(path: &Path, content: &str) {
    std::fs::write(path, content).unwrap();
}

fn commit_file(dir: &Path, name: &str) -> String {
    write(&dir.join(name), "x\n");
    git(dir, &["add", name]);
    git(dir, &["commit", "-q", "-m", name]);
    git(dir, &["rev-parse", "HEAD"])
}

fn init(dir: &Path) {
    std::fs::create_dir_all(dir).unwrap();
    git(dir, &["init", "-q", "-b", "main"]);
    commit_file(dir, "a.txt");
}

struct Effects;

impl CleanupEffects for Effects {
    fn session_forgotten(&self) {}
    fn threads_deleted(&self, _ids: &[String]) {}
}

struct Fixture {
    _dir: tempfile::TempDir,
    root: PathBuf,
    repo: PathBuf,
    db: SharedDb,
    agents: AgentRuntimeState,
}

/// Workspace "W" with the repo-root session "root". Everything lives inside one temp directory.
fn fixture() -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let repo = root.join("repo");
    init(&repo);
    write(&repo.join(".git/info/exclude"), ".worktrees/\n");
    let db: SharedDb = Arc::new(Mutex::new(Database::open_in_memory().unwrap()));
    {
        let db = db.lock().unwrap();
        db.create_workspace("W", "W", &repo.to_string_lossy())
            .unwrap();
        db.create_session(&session_row("S-root", "W", "root"))
            .unwrap();
    }
    Fixture {
        _dir: dir,
        root,
        repo,
        db,
        agents: AgentRuntimeState::bootstrap().unwrap(),
    }
}

/// Adds `lib` to the repository, and `deep` inside `lib`, both published on their `origin/main`.
fn with_submodules(fx: &Fixture, gitmodules_ignore: Option<&str>) {
    let deep = fx.root.join("deep-src");
    init(&deep);
    let lib = fx.root.join("lib-src");
    init(&lib);
    git(
        &lib,
        &["submodule", "add", "-q", &deep.to_string_lossy(), "deep"],
    );
    git(&lib, &["commit", "-q", "-m", "deep"]);
    git(
        &fx.repo,
        &["submodule", "add", "-q", &lib.to_string_lossy(), "lib"],
    );
    if let Some(ignore) = gitmodules_ignore {
        git(
            &fx.repo,
            &[
                "config",
                "-f",
                ".gitmodules",
                "submodule.lib.ignore",
                ignore,
            ],
        );
        git(&fx.repo, &["add", ".gitmodules"]);
    }
    git(&fx.repo, &["commit", "-q", "-m", "lib"]);
}

fn init_lib(worktree: &Path) {
    git(worktree, &["submodule", "update", "--init", "-q", "lib"]);
}

fn init_lib_and_deep(worktree: &Path) {
    git(
        worktree,
        &["submodule", "update", "--init", "--recursive", "-q"],
    );
}

/// Session `S-<name>` on branch `nergal/<name>`.
fn add_session_targeting(fx: &Fixture, name: &str, merge_target: Option<&str>) -> PathBuf {
    let worktree = fx.repo.join(".worktrees").join(name);
    let branch = format!("nergal/{name}");
    git(
        &fx.repo,
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            &branch,
            &worktree.to_string_lossy(),
        ],
    );
    let mut row = session_row(&format!("S-{name}"), "W", name);
    row.worktree_path = Some(worktree.clone());
    row.worktree_branch = Some(branch);
    row.merge_target = merge_target.map(str::to_string);
    fx.db.lock().unwrap().create_session(&row).unwrap();
    worktree
}

fn add_session(fx: &Fixture, name: &str) -> PathBuf {
    add_session_targeting(fx, name, None)
}

fn record(fx: &Fixture) -> PathBuf {
    fx.root.join("deleted-branches.log")
}

fn gathered(fx: &Fixture) -> Gathered {
    gather(&fx.db, "W", &fx.root.join("no-obsidian.toml")).unwrap()
}

fn finished(fx: &Fixture, removed: Removed) -> Result<Vec<CleanupNotice>, DeleteError> {
    finish(&fx.db, &fx.agents, &Effects, removed)
}

fn delete(fx: &Fixture, accepted: &[&str]) -> Result<Vec<CleanupNotice>, DeleteError> {
    let accepted: Vec<String> = accepted.iter().map(|id| id.to_string()).collect();
    let removed = remove(gathered(fx), &accepted, &record(fx));
    finished(fx, removed)
}

fn kept_error(result: Result<Vec<CleanupNotice>, DeleteError>) -> String {
    match result {
        Ok(notices) => panic!("expected a partial delete, got Ok({notices:?})"),
        Err(e) => e.message,
    }
}

fn workspace_exists(fx: &Fixture) -> bool {
    let db = fx.db.lock().unwrap();
    db.get_workspaces().unwrap().iter().any(|w| w.id == "W")
}

fn session_exists(fx: &Fixture, id: &str) -> bool {
    fx.db.lock().unwrap().find_session(id).unwrap().is_some()
}

fn branch_tip(fx: &Fixture, branch: &str) -> Option<String> {
    let reference = format!("refs/heads/{branch}");
    let tip = git(
        &fx.repo,
        &["for-each-ref", "--format=%(objectname)", &reference],
    );
    (!tip.is_empty()).then_some(tip)
}

fn publish(fx: &Fixture, branch: &str, sha: &str) {
    let reference = format!("refs/remotes/origin/{branch}");
    git(&fx.repo, &["update-ref", &reference, sha]);
}

fn has_notice(notices: &[CleanupNotice], kind: &str, needle: &str) -> bool {
    notices
        .iter()
        .any(|n| n.kind == kind && n.message.contains(needle))
}

#[test]
fn workspace_delete_keeps_a_branch_with_local_only_commits() {
    let fx = fixture();
    let docs = add_session(&fx, "docs");
    let sha = commit_file(&docs, "local.txt");

    let notices = delete(&fx, &[]).unwrap();

    assert!(!workspace_exists(&fx));
    assert!(!docs.exists());
    assert_eq!(branch_tip(&fx, "nergal/docs"), Some(sha));
    assert!(
        has_notice(&notices, "branch_kept", "nergal/docs"),
        "{notices:?}"
    );
}

#[test]
fn workspace_delete_records_the_branch_it_deletes() {
    let fx = fixture();
    let api = add_session(&fx, "api");
    let sha = commit_file(&api, "api.txt");
    publish(&fx, "nergal/api", &sha);

    let notices = delete(&fx, &[]).unwrap();

    assert_eq!(branch_tip(&fx, "nergal/api"), None);
    let lines = std::fs::read_to_string(record(&fx)).unwrap_or_default();
    assert_eq!(lines.lines().count(), 1, "{lines}");
    for part in [&*fx.repo.to_string_lossy(), "nergal/api", &sha] {
        assert!(lines.contains(part), "{lines}");
    }
    let restore = format!("git branch nergal/api {sha}");
    assert!(
        has_notice(&notices, "branch_deleted", &restore),
        "{notices:?}"
    );
}

#[test]
fn workspace_delete_uses_the_merge_target_of_each_session() {
    let fx = fixture();
    let a = add_session_targeting(&fx, "a", Some("dev"));
    let b = add_session(&fx, "b");
    let sha_a = commit_file(&a, "a-work.txt");
    let sha_b = commit_file(&b, "b-work.txt");
    let tree = format!("{sha_a}^{{tree}}");
    let merge = git(
        &fx.repo,
        &["commit-tree", "-p", &sha_a, "-p", &sha_b, "-m", "m", &tree],
    );
    git(&fx.repo, &["branch", "dev", &merge]);

    let _ = delete(&fx, &[]);

    assert_eq!(branch_tip(&fx, "nergal/a"), None);
    assert_eq!(branch_tip(&fx, "nergal/b"), Some(sha_b));
}

#[test]
fn workspace_delete_with_a_worktree_folder_deleted_by_hand() {
    let fx = fixture();
    let docs = add_session(&fx, "docs");
    let sha = commit_file(&docs, "local.txt");
    std::fs::remove_dir_all(&docs).unwrap();

    let result = delete(&fx, &[]);

    assert!(result.is_ok(), "{result:?}");
    assert!(!workspace_exists(&fx));
    assert_eq!(branch_tip(&fx, "nergal/docs"), Some(sha));
}

#[test]
fn a_database_error_still_reports_the_deleted_branches() {
    let fx = fixture();
    let a = add_session(&fx, "a");
    let sha = commit_file(&a, "a-work.txt");
    publish(&fx, "nergal/a", &sha);
    fx.db
        .lock()
        .unwrap()
        .conn()
        .execute_batch(
            "CREATE TRIGGER keep_sessions BEFORE DELETE ON sessions
               BEGIN SELECT RAISE(ABORT, 'rows refused'); END;
             CREATE TRIGGER keep_workspaces BEFORE DELETE ON workspaces
               BEGIN SELECT RAISE(ABORT, 'rows refused'); END;",
        )
        .unwrap();

    let result = delete(&fx, &[]);

    let error = result.expect_err("the database refused the row deletion");
    let restore = format!("git branch nergal/a {sha}");
    assert!(
        has_notice(&error.notices, "branch_deleted", &restore),
        "{error:?}"
    );
    assert!(workspace_exists(&fx));
}

#[test]
fn accepted_uncommitted_changes_go_with_the_worktree() {
    let fx = fixture();
    let docs = add_session(&fx, "docs");
    write(&docs.join("new.txt"), "new\n");

    let result = delete(&fx, &["S-docs"]);

    assert!(result.is_ok(), "{result:?}");
    assert!(!docs.exists());
    assert!(!workspace_exists(&fx));
}

#[test]
fn changes_made_after_the_dialog_keep_the_worktree() {
    let fx = fixture();
    let alpha = add_session(&fx, "alpha");
    let bravo = add_session(&fx, "bravo");
    write(&bravo.join("new.txt"), "new\n");

    let message = kept_error(delete(&fx, &[]));

    assert!(!alpha.exists());
    assert!(!session_exists(&fx, "S-alpha"));
    assert!(workspace_exists(&fx));
    assert!(session_exists(&fx, "S-root"));
    assert!(session_exists(&fx, "S-bravo"));
    assert!(bravo.join("new.txt").exists());
    assert!(message.contains("bravo"), "{message}");
    assert!(message.contains("uncommitted changes"), "{message}");
}

#[test]
fn commits_on_no_branch_keep_an_unaccepted_worktree() {
    let fx = fixture();
    let docs = add_session(&fx, "docs");
    git(&docs, &["checkout", "-q", "--detach"]);
    commit_file(&docs, "detached.txt");

    let message = kept_error(delete(&fx, &[]));

    assert!(docs.join("detached.txt").exists());
    assert!(session_exists(&fx, "S-docs"));
    assert!(message.contains("commits on no branch"), "{message}");
}

#[test]
fn a_half_deleted_worktree_does_not_count_as_clean() {
    let fx = fixture();
    let docs = add_session(&fx, "docs");
    std::fs::remove_file(docs.join(".git")).unwrap();
    write(&docs.join("notes.txt"), "notes\n");

    let first = delete(&fx, &[]);

    assert!(first.is_err(), "{first:?}");
    assert!(docs.join("notes.txt").exists());

    let second = delete(&fx, &["S-docs"]);

    assert!(second.is_ok(), "{second:?}");
    assert!(!docs.exists());
    assert!(!workspace_exists(&fx));
}

#[test]
fn git_settings_do_not_hide_changes() {
    let fx = fixture();
    with_submodules(&fx, Some("all"));
    git(&fx.repo, &["config", "status.showUntrackedFiles", "no"]);
    let alpha = add_session(&fx, "alpha");
    write(&alpha.join("new.txt"), "new\n");
    let bravo = add_session(&fx, "bravo");
    init_lib(&bravo);
    write(&bravo.join("lib/a.txt"), "modified\n");

    let message = kept_error(delete(&fx, &[]));

    assert!(alpha.join("new.txt").exists());
    assert_eq!(
        std::fs::read_to_string(bravo.join("lib/a.txt"))
            .ok()
            .as_deref(),
        Some("modified\n")
    );
    assert!(
        message.contains("alpha") && message.contains("bravo"),
        "{message}"
    );
}

#[test]
fn unpublished_submodule_commits_keep_the_worktree() {
    let fx = fixture();
    with_submodules(&fx, None);
    let docs = add_session(&fx, "docs");
    init_lib(&docs);
    let sha = commit_file(&docs.join("lib"), "unpublished.txt");
    git(&docs, &["add", "lib"]);
    git(&docs, &["commit", "-q", "-m", "bump lib"]);

    let message = kept_error(delete(&fx, &[]));

    assert!(docs.join("lib/unpublished.txt").exists());
    git(&docs.join("lib"), &["cat-file", "-e", &sha]);
    assert!(message.contains("submodule"), "{message}");
}

#[test]
fn files_in_an_unreadable_submodule_folder_keep_the_worktree() {
    let fx = fixture();
    with_submodules(&fx, None);
    let alpha = add_session(&fx, "alpha");
    let bravo = add_session(&fx, "bravo");
    let charlie = add_session(&fx, "charlie");
    init_lib(&charlie);
    let files = [
        alpha.join("lib/new.txt"),
        bravo.join("lib/new.txt"),
        charlie.join("lib/deep/new.txt"),
    ];
    for file in &files {
        write(file, "new\n");
    }
    write(&bravo.join("lib/.git"), "gitdir: ../nowhere/lib\n");

    let message = kept_error(delete(&fx, &[]));

    for file in &files {
        assert!(file.exists(), "{}", file.display());
    }
    for name in ["alpha", "bravo", "charlie"] {
        assert!(message.contains(name), "{message}");
    }
}

#[test]
fn empty_and_published_submodules_are_not_at_risk() {
    let fx = fixture();
    with_submodules(&fx, None);
    let alpha = add_session(&fx, "alpha");
    let bravo = add_session(&fx, "bravo");
    init_lib_and_deep(&bravo);

    let result = delete(&fx, &[]);

    assert!(result.is_ok(), "{result:?}");
    assert!(!alpha.exists());
    assert!(!bravo.exists());
    assert!(!workspace_exists(&fx));
}

#[test]
fn a_session_created_during_the_deletion_is_kept() {
    let fx = fixture();
    let a = add_session(&fx, "a");

    let removed = remove(gathered(&fx), &[], &record(&fx));
    fx.db
        .lock()
        .unwrap()
        .create_session(&session_row("S-late", "W", "sess-late"))
        .unwrap();
    let message = kept_error(finished(&fx, removed));

    assert!(!a.exists());
    assert!(!session_exists(&fx, "S-a"));
    assert!(workspace_exists(&fx));
    assert!(session_exists(&fx, "S-late"));
    assert!(message.contains("sess-late"), "{message}");
}

#[test]
fn untracked_files_hidden_by_the_submodules_own_settings_are_at_risk() {
    let fx = fixture();
    with_submodules(&fx, None);
    let docs = add_session(&fx, "docs");
    init_lib(&docs);
    let lib = docs.join("lib");
    git(&lib, &["config", "status.showUntrackedFiles", "no"]);
    write(&lib.join("new.txt"), "new\n");

    assert_eq!(
        worktree_risks(&docs, &fx.repo),
        vec![WorktreeRisk::Submodule]
    );
}

#[test]
fn changes_in_a_gitlink_without_gitmodules_are_at_risk() {
    let fx = fixture();
    with_submodules(&fx, None);
    git(&fx.repo, &["rm", "-q", "--cached", ".gitmodules"]);
    std::fs::remove_file(fx.repo.join(".gitmodules")).unwrap();
    git(&fx.repo, &["commit", "-q", "-m", "gitlink only"]);
    let docs = add_session(&fx, "docs");
    let lib_src = fx.root.join("lib-src");
    git(&docs, &["clone", "-q", &lib_src.to_string_lossy(), "lib"]);
    write(&docs.join("lib/a.txt"), "modified\n");

    assert_eq!(
        worktree_risks(&docs, &fx.repo),
        vec![WorktreeRisk::Submodule]
    );
}

#[test]
fn a_broken_git_entry_in_a_nested_submodule_is_unreadable() {
    let fx = fixture();
    with_submodules(&fx, None);
    let docs = add_session(&fx, "docs");
    init_lib(&docs);
    write(&docs.join("lib/deep/.git"), "gitdir: ../nowhere/deep\n");

    assert_eq!(
        worktree_risks(&docs, &fx.repo),
        vec![WorktreeRisk::Unreadable]
    );
}

#[test]
fn unpublished_commits_only_in_a_nested_submodule_are_at_risk() {
    let fx = fixture();
    with_submodules(&fx, None);
    let docs = add_session(&fx, "docs");
    init_lib_and_deep(&docs);
    let deep = docs.join("lib/deep");
    git(&deep, &["checkout", "-q", "-b", "side"]);
    commit_file(&deep, "unpublished.txt");
    git(&deep, &["checkout", "-q", "--detach", "origin/main"]);

    assert_eq!(
        worktree_risks(&docs, &fx.repo),
        vec![WorktreeRisk::Submodule]
    );
}
