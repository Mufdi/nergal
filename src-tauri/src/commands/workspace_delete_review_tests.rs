use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use super::*;
use crate::ctl::fake_host::session_row;
use crate::db::Database;

fn git(dir: &Path, args: &[&str]) -> String {
    let (ok, stdout, stderr) = try_git(dir, args);
    assert!(ok, "git {args:?}: {stderr}");
    stdout
}

fn try_git(dir: &Path, args: &[&str]) -> (bool, String, String) {
    let out = std::process::Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
        .args(["-c", "protocol.file.allow=always"])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).trim().to_string(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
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

fn fixture() -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let repo = root.join("repo");
    init(&repo);
    write(&repo.join(".git/info/exclude"), ".worktrees/\n.claude/\n");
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

fn with_submodule(fx: &Fixture) {
    let lib = fx.root.join("lib-src");
    init(&lib);
    commit_file(&lib, "b.txt");
    git(
        &fx.repo,
        &["submodule", "add", "-q", &lib.to_string_lossy(), "lib"],
    );
    git(&fx.repo, &["commit", "-q", "-m", "lib"]);
}

fn init_lib(worktree: &Path) {
    git(worktree, &["submodule", "update", "--init", "-q", "lib"]);
}

fn add_session_on(fx: &Fixture, name: &str, branch: &str) -> PathBuf {
    let worktree = fx.repo.join(".worktrees").join(name);
    git(
        &fx.repo,
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            branch,
            &worktree.to_string_lossy(),
        ],
    );
    let mut row = session_row(&format!("S-{name}"), "W", name);
    row.worktree_path = Some(worktree.clone());
    row.worktree_branch = Some(branch.to_string());
    fx.db.lock().unwrap().create_session(&row).unwrap();
    worktree
}

fn add_session(fx: &Fixture, name: &str) -> PathBuf {
    add_session_on(fx, name, &format!("nergal/{name}"))
}

fn publish(fx: &Fixture, branch: &str, sha: &str) {
    let reference = format!("refs/remotes/origin/{branch}");
    git(&fx.repo, &["update-ref", &reference, sha]);
}

/// The deletion with nothing accepted.
fn delete(fx: &Fixture) -> Result<Vec<CleanupNotice>, DeleteError> {
    let gathered = gather(&fx.db, "W", &fx.root.join("no-obsidian.toml")).unwrap();
    let removed = remove(gathered, &[], &fx.root.join("deleted-branches.log"));
    finish(&fx.db, &fx.agents, &Effects, removed)
}

fn kept_error(fx: &Fixture) -> String {
    match delete(fx) {
        Ok(notices) => panic!("expected the session to be kept, got Ok({notices:?})"),
        Err(e) => e.message,
    }
}

fn git_dir(worktree: &Path) -> PathBuf {
    PathBuf::from(git(worktree, &["rev-parse", "--absolute-git-dir"]))
}

/// The state the reproductions rest on: git itself reports nothing to lose.
fn assert_status_is_empty(dir: &Path) {
    assert_eq!(git(dir, &["status", "--porcelain"]), "", "premise");
}

#[cfg(unix)]
fn stop_rebase_at_first_commit(dir: &Path, base: &str) {
    git(
        dir,
        &[
            "-c",
            "sequence.editor=sed -i -e 1s/^pick/edit/",
            "rebase",
            "-q",
            "-i",
            "--autostash",
            base,
        ],
    );
}

#[cfg(unix)]
#[test]
fn changes_saved_by_a_paused_rebase_keep_the_worktree() {
    let fx = fixture();
    let docs = add_session(&fx, "docs");
    for content in ["one", "two"] {
        write(&docs.join("f"), content);
        git(&docs, &["add", "f"]);
        git(&docs, &["commit", "-q", "-m", content]);
    }
    publish(&fx, "nergal/docs", &git(&docs, &["rev-parse", "HEAD"]));
    write(&docs.join("f"), "unsaved");
    stop_rebase_at_first_commit(&docs, "HEAD~2");
    let saved = git_dir(&docs).join("rebase-merge/autostash");
    assert!(saved.is_file(), "premise");
    assert_status_is_empty(&docs);

    let message = kept_error(&fx);

    assert!(saved.is_file());
    assert!(docs.exists());
    assert!(message.contains("uncommitted changes"), "{message}");
}

#[test]
fn changes_saved_by_a_paused_merge_keep_the_worktree() {
    let fx = fixture();
    let docs = add_session(&fx, "docs");
    git(&fx.repo, &["checkout", "-q", "-b", "other"]);
    git(&fx.repo, &["commit", "-q", "--allow-empty", "-m", "empty"]);
    git(&fx.repo, &["checkout", "-q", "main"]);
    write(&docs.join("a.txt"), "unsaved\n");
    git(
        &docs,
        &[
            "merge",
            "-q",
            "--no-ff",
            "--no-commit",
            "--autostash",
            "other",
        ],
    );
    let saved = git_dir(&docs).join("MERGE_AUTOSTASH");
    assert!(saved.is_file(), "premise");
    assert_status_is_empty(&docs);

    let message = kept_error(&fx);

    assert!(saved.is_file());
    assert!(message.contains("uncommitted changes"), "{message}");
}

#[test]
fn changes_saved_by_a_paused_apply_rebase_keep_the_worktree() {
    let fx = fixture();
    let docs = add_session(&fx, "docs");
    write(&docs.join("a.txt"), "ours\n");
    git(&docs, &["commit", "-q", "-am", "ours"]);
    commit_file(&docs, "g");
    publish(&fx, "nergal/docs", &git(&docs, &["rev-parse", "HEAD"]));
    write(&fx.repo.join("a.txt"), "theirs\n");
    git(&fx.repo, &["commit", "-q", "-am", "theirs"]);
    write(&docs.join("g"), "unsaved\n");
    let (stopped, ..) = try_git(&docs, &["rebase", "--apply", "--autostash", "main"]);
    assert!(!stopped, "premise: the rebase stops on a conflict");
    git(&docs, &["checkout", "-q", "HEAD", "--", "a.txt"]);
    let saved = git_dir(&docs).join("rebase-apply/autostash");
    assert!(saved.is_file(), "premise");
    assert_status_is_empty(&docs);

    let message = kept_error(&fx);

    assert!(saved.is_file());
    assert!(message.contains("uncommitted changes"), "{message}");
}

#[cfg(unix)]
#[test]
fn changes_saved_by_a_paused_rebase_in_a_submodule_keep_the_worktree() {
    let fx = fixture();
    with_submodule(&fx);
    let docs = add_session(&fx, "docs");
    init_lib(&docs);
    let lib = docs.join("lib");
    write(&lib.join("b.txt"), "unsaved\n");
    stop_rebase_at_first_commit(&lib, "HEAD~1");
    let saved = git_dir(&lib).join("rebase-merge/autostash");
    assert!(saved.is_file(), "premise");
    assert_status_is_empty(&docs);

    let message = kept_error(&fx);

    assert!(saved.is_file());
    assert!(message.contains("work in a submodule"), "{message}");
}

#[test]
fn work_in_a_worktree_inside_the_session_folder_keeps_it() {
    let fx = fixture();
    let docs = add_session(&fx, "docs");
    git(
        &docs,
        &["worktree", "add", "-q", "-b", "side", ".claude/worktrees/x"],
    );
    let nested = docs.join(".claude/worktrees/x");
    write(&nested.join("work.txt"), "work\n");
    assert_status_is_empty(&docs);

    let message = kept_error(&fx);

    assert!(docs.join("a.txt").exists());
    assert!(nested.join("work.txt").exists());
    assert!(message.contains("uncommitted changes"), "{message}");
}

#[test]
fn a_worktree_inside_the_session_folder_adds_its_own_reasons() {
    let fx = fixture();
    with_submodule(&fx);
    let docs = add_session(&fx, "docs");
    init_lib(&docs);
    write(&docs.join("lib/new.txt"), "work\n");
    git(
        &docs,
        &["worktree", "add", "-q", "-b", "side", ".claude/worktrees/x"],
    );
    let nested = docs.join(".claude/worktrees/x");
    let other = git(&fx.root.join("repo"), &["rev-parse", "HEAD~1"]);
    git(
        &nested,
        &[
            "update-index",
            "--cacheinfo",
            &format!("160000,{other},lib"),
        ],
    );

    assert_eq!(
        at_risk(&fx),
        vec![entry("docs", "uncommitted"), entry("docs", "submodule")]
    );
}

#[cfg(unix)]
#[test]
fn a_broken_worktree_entry_elsewhere_does_not_flag_the_session() {
    let fx = fixture();
    add_session(&fx, "docs");
    let parent = fx.root.join("parent");
    std::fs::create_dir(&parent).unwrap();
    let stale = parent.join("stale");
    git(
        &fx.repo,
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            "stale",
            &stale.to_string_lossy(),
        ],
    );
    std::fs::remove_dir_all(&parent).unwrap();
    write(&parent, "a file\n");

    assert_eq!(at_risk(&fx), vec![]);
}

fn entry(name: &str, reason: &'static str) -> AtRisk {
    AtRisk {
        session_id: format!("S-{name}"),
        session_name: name.to_string(),
        folder: name.to_string(),
        reason,
    }
}

/// Sessions in name order, the reasons of each one as the preview gave them.
fn at_risk(fx: &Fixture) -> Vec<AtRisk> {
    let mut at_risk = preview(&fx.db, "W").unwrap().at_risk;
    at_risk.sort_by(|a, b| a.session_id.cmp(&b.session_id));
    at_risk
}

#[test]
fn a_worktree_with_two_kinds_of_loss_is_listed_under_both() {
    let fx = fixture();
    write(&fx.repo.join("f"), "one\n");
    git(&fx.repo, &["add", "f"]);
    with_submodule(&fx);
    let docs = add_session(&fx, "docs");
    git(&docs, &["checkout", "-q", "--detach"]);
    commit_file(&docs, "detached.txt");
    write(&docs.join("scratch.txt"), "scratch\n");
    let ui = add_session(&fx, "ui");
    init_lib(&ui);
    commit_file(&ui.join("lib"), "unpublished.txt");
    write(&ui.join("f"), "two\n");

    assert_eq!(
        at_risk(&fx),
        vec![
            entry("docs", "uncommitted"),
            entry("docs", "detached_commits"),
            entry("ui", "uncommitted"),
            entry("ui", "submodule"),
        ]
    );
}

#[test]
fn submodule_work_alone_is_listed_once() {
    let fx = fixture();
    with_submodule(&fx);
    let ui = add_session(&fx, "ui");
    init_lib(&ui);
    write(&ui.join("lib/new.txt"), "new\n");

    assert_eq!(at_risk(&fx), vec![entry("ui", "submodule")]);
}

#[cfg(unix)]
struct Restore(PathBuf);

#[cfg(unix)]
impl Drop for Restore {
    fn drop(&mut self) {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&self.0, std::fs::Permissions::from_mode(0o755));
    }
}

#[cfg(unix)]
#[test]
fn a_folder_that_git_cannot_open_keeps_the_worktree() {
    use std::os::unix::fs::PermissionsExt;
    let fx = fixture();
    let docs = add_session(&fx, "docs");
    let data = docs.join("data");
    std::fs::create_dir(&data).unwrap();
    write(&data.join("row"), "row\n");
    std::fs::set_permissions(&data, std::fs::Permissions::from_mode(0o000)).unwrap();
    let _restore = Restore(data.clone());
    assert!(
        std::fs::read_dir(&data).is_err(),
        "premise: this user cannot open a folder of mode 000 (the test cannot run as root)"
    );
    assert_status_is_empty(&docs);

    let message = kept_error(&fx);

    assert!(data.exists());
    assert!(docs.join("a.txt").exists(), "{message}");
    assert!(message.contains("docs"), "{message}");
}

#[test]
fn a_repository_created_inside_the_worktree_keeps_it() {
    let fx = fixture();
    let docs = add_session(&fx, "docs");
    std::fs::remove_file(docs.join(".git")).unwrap();
    git(&docs, &["init", "-q", "-b", "main"]);
    git(&docs, &["add", "-A"]);
    git(&docs, &["commit", "-q", "-m", "only here"]);
    let sha = git(&docs, &["rev-parse", "HEAD"]);
    assert_status_is_empty(&docs);

    let result = delete(&fx);

    assert!(docs.join("a.txt").exists(), "{result:?}");
    git(&docs, &["cat-file", "-e", &sha]);
    assert!(result.is_err(), "{result:?}");
}

#[test]
fn a_setting_that_points_git_at_another_folder_keeps_the_worktree() {
    let fx = fixture();
    let docs = add_session(&fx, "docs");
    write(&docs.join("new.txt"), "new\n");
    let copy = fx.root.join("clean-copy");
    std::fs::create_dir(&copy).unwrap();
    std::fs::copy(docs.join("a.txt"), copy.join("a.txt")).unwrap();
    git(&fx.repo, &["config", "extensions.worktreeConfig", "true"]);
    let copy = copy.to_string_lossy().into_owned();
    git(&docs, &["config", "--worktree", "core.worktree", &copy]);
    assert_status_is_empty(&docs);

    let result = delete(&fx);

    assert!(docs.join("new.txt").exists(), "{result:?}");
    assert!(result.is_err(), "{result:?}");
}

fn deleted_message(notices: &[CleanupNotice], branch: &str) -> String {
    let start = format!("Branch {branch} deleted");
    notices
        .iter()
        .find(|n| n.kind == "branch_deleted" && n.message.starts_with(&start))
        .unwrap_or_else(|| panic!("no deletion of {branch} in {notices:?}"))
        .message
        .clone()
}

fn published_session(fx: &Fixture, name: &str, branch: &str) -> String {
    let worktree = add_session_on(fx, name, branch);
    let sha = commit_file(&worktree, &format!("{name}.work"));
    publish(fx, branch, &sha);
    sha
}

#[test]
fn the_restore_command_quotes_an_unusual_branch_name() {
    let fx = fixture();
    let odd = "nergal/x;touch${IFS}pwn";
    let sha_odd = published_session(&fx, "x", odd);
    let sha_a = published_session(&fx, "a", "nergal/a");

    let notices = delete(&fx).unwrap();

    let odd_message = deleted_message(&notices, odd);
    assert!(
        odd_message.ends_with(&format!("git branch '{odd}' {sha_odd}")),
        "{odd_message}"
    );
    let plain = deleted_message(&notices, "nergal/a");
    assert!(
        plain.ends_with(&format!("git branch nergal/a {sha_a}")),
        "{plain}"
    );
}

/// Git allows `'` in a branch name, which plain single quotes would not hold.
#[cfg(unix)]
#[test]
fn the_restore_command_holds_a_name_with_a_quote_as_one_word() {
    let fx = fixture();
    let odd = "nergal/q';true;'";
    let sha = published_session(&fx, "q", odd);

    let notices = delete(&fx).unwrap();

    let message = deleted_message(&notices, odd);
    let (_, arguments) = message
        .split_once("run: git branch ")
        .unwrap_or_else(|| panic!("no restore command in {message}"));
    let words = std::process::Command::new("sh")
        .args(["-c", &format!("printf '%s\\n' {arguments}")])
        .current_dir(&fx.root)
        .output()
        .unwrap();
    assert_eq!(
        String::from_utf8_lossy(&words.stdout),
        format!("{odd}\n{sha}\n"),
        "{message}"
    );
}
