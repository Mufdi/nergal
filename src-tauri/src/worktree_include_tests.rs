use std::cell::RefCell;
use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex, Once};

use super::create_worktree;
use super::include::{Notice, Skipped, set_include_listener};
use super::loss::worktree_risks;
use crate::agents::AgentId;
use crate::agents::claude_code::plan::{PlanWatcher, SharedPlanWatcher};
use crate::agents::state::AgentRuntimeState;
use crate::commands::{CreateSessionInput, create_session_core, open_branch_session_core};
use crate::db::{Database, SharedDb};
use crate::mcp::worktree_sessions::{
    BuildStamp, PendingWorktreeRequest, RequestKind, build_worktree_session,
};
use crate::models::Session;

const LIST: &str = ".worktreeinclude";
const SYMLINK: &str = "symbolic link";
const EXISTS: &str = "already in the worktree";
const OVER_LIMIT: &str = "over the limit of 1,000 files or 256 MiB";
const OTHER_REPO: &str = "another repository or worktree";

thread_local! {
    // The listener is process-wide and tests run in parallel; the copy runs on the creating
    // thread, so each test sees only its own notices.
    static NOTICES: RefCell<Vec<Notice>> = const { RefCell::new(Vec::new()) };
}

fn listen() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        set_include_listener(Some(Arc::new(|notice: &Notice| {
            NOTICES.with_borrow_mut(|all| all.push(notice.clone()));
        })));
    });
}

fn notices() -> Vec<Notice> {
    NOTICES.with_borrow(Clone::clone)
}

fn the_notice(worktree: &str) -> Notice {
    let all = notices();
    assert_eq!(all.len(), 1, "one notice for {worktree}: {all:?}");
    assert_eq!(all[0].worktree, worktree);
    all[0].clone()
}

fn skipped(pairs: &[(&str, &str)]) -> Vec<Skipped> {
    pairs
        .iter()
        .map(|(path, reason)| Skipped {
            path: (*path).into(),
            reason: (*reason).into(),
        })
        .collect()
}

#[track_caller]
fn assert_left_out(worktree: &str, expected: &[(&str, &str)]) {
    let notice = the_notice(worktree);
    assert_eq!(notice.skipped, skipped(expected));
    assert_eq!(notice.total, expected.len());
    assert_eq!(notice.problem, None);
}

#[track_caller]
fn assert_problem(worktree: &str, problem: &str) {
    let notice = the_notice(worktree);
    assert_eq!(notice.problem.as_deref(), Some(problem));
    assert_eq!(notice.skipped, Vec::new(), "a list problem names no file");
    assert_eq!(notice.total, 0);
}

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .args(args)
        .current_dir(dir)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

fn write(root: &Path, name: &str, content: &str) {
    let path = root.join(name);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

fn read(root: &Path, name: &str) -> Option<String> {
    fs::read_to_string(root.join(name)).ok()
}

fn missing(root: &Path, name: &str) -> bool {
    fs::symlink_metadata(root.join(name)).is_err()
}

fn mode(path: &Path) -> u32 {
    fs::metadata(path).unwrap().permissions().mode() & 0o777
}

fn set_mode(path: &Path, mode: u32) {
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
}

struct Repo {
    tmp: tempfile::TempDir,
    root: PathBuf,
}

impl Repo {
    fn new(gitignore: &str) -> Self {
        listen();
        NOTICES.with_borrow_mut(Vec::clear);
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().canonicalize().unwrap().join("repo");
        fs::create_dir(&root).unwrap();
        git(&root, &["init", "-q", "-b", "main"]);
        let hooks = root.join(".git/hooks");
        for (key, value) in [
            ("user.email", "t@example.invalid"),
            ("user.name", "t"),
            ("commit.gpgsign", "false"),
            // The XDG default excludes file is read even with an empty global config.
            ("core.excludesFile", "/dev/null"),
            ("core.hooksPath", hooks.to_str().unwrap()),
        ] {
            git(&root, &["config", key, value]);
        }
        write(&root, ".gitignore", gitignore);
        git(&root, &["add", ".gitignore"]);
        git(&root, &["commit", "-q", "-m", "init"]);
        Repo { tmp, root }
    }

    fn write(&self, name: &str, content: &str) {
        write(&self.root, name, content);
    }

    fn list(&self, lines: &str) {
        self.write(LIST, lines);
    }

    fn commit(&self, name: &str, content: &str) {
        self.write(name, content);
        git(&self.root, &["add", "-f", name]);
        git(&self.root, &["commit", "-q", "-m", name]);
    }

    fn branch(&self, name: &str, change: impl FnOnce(&Path)) {
        git(&self.root, &["checkout", "-q", "-b", name]);
        change(&self.root);
        git(&self.root, &["commit", "-q", "-m", name]);
        git(&self.root, &["checkout", "-q", "main"]);
    }

    fn create(&self, slug: &str) -> PathBuf {
        create_worktree(&self.root, slug).unwrap()
    }
}

struct App {
    db: SharedDb,
    agents: AgentRuntimeState,
    watcher: SharedPlanWatcher,
}

impl App {
    fn new(repo: &Repo) -> Self {
        let db = Database::open_in_memory().unwrap();
        db.create_workspace("W1", "W1", &repo.root.to_string_lossy())
            .unwrap();
        App {
            db: Arc::new(Mutex::new(db)),
            agents: AgentRuntimeState::bootstrap().unwrap(),
            watcher: Arc::new(Mutex::new(PlanWatcher::for_tests().unwrap())),
        }
    }

    fn new_session(&self, name: &str) -> Session {
        create_session_core(
            &self.db,
            &self.agents,
            &self.watcher,
            CreateSessionInput {
                workspace_id: "W1".into(),
                name: name.into(),
                agent: AgentId::claude_code(),
                launch_options: None,
                env_shells: None,
                stamp: BuildStamp::next_with_ts(1_700_000_000),
            },
        )
        .unwrap()
    }

    /// The first session of a workspace uses the repository root, the next one a worktree.
    fn worktree_session(&self, name: &str) -> (Session, PathBuf, String) {
        self.new_session("root");
        let session = self.new_session(name);
        let path = session.worktree_path.clone().unwrap();
        let slug = path.file_name().unwrap().to_string_lossy().into_owned();
        assert!(
            self.db
                .lock()
                .unwrap()
                .find_session(&session.id)
                .unwrap()
                .is_some(),
            "the session exists"
        );
        (session, path, slug)
    }

    fn open_branch(&self, branch: &str) -> PathBuf {
        let (session, _) =
            open_branch_session_core(&self.db, "W1", branch, 1_700_000_000, Vec::new()).unwrap();
        session.worktree_path.unwrap()
    }

    fn approve(&self, repo: &Repo) -> PathBuf {
        let request = PendingWorktreeRequest {
            settings_cwd: None,
            id: "r1".into(),
            kind: RequestKind::Create,
            requesting_session: "s1".into(),
            workspace_id: "W1".into(),
            repo_path: repo.root.clone(),
            branch_name: Some("asked".into()),
            prompt: "do the thing".into(),
            agent: None,
            permission_preset: None,
            startup_command: None,
            allow_skip_in_cycle: false,
            launch_options: None,
            created_at: 1_700_000_000,
            timeout_secs: 3600,
        };
        let (session, _) = build_worktree_session(
            &request,
            None,
            None,
            None,
            None,
            &self.db,
            &self.agents,
            &self.watcher,
            BuildStamp::next_with_ts(1_700_000_001),
            &|_: &Path| AgentId::claude_code(),
        )
        .unwrap();
        session.worktree_path.unwrap()
    }
}

#[test]
fn a_listed_ignored_file_is_copied() {
    let repo = Repo::new(".env\n");
    repo.write(".env", "A=1");
    repo.write("apps/web/.env", "B=2");
    repo.list(".env\n");

    let wt = repo.create("docs-1");

    assert_eq!(read(&wt, ".env").as_deref(), Some("A=1"));
    assert_eq!(read(&wt, "apps/web/.env").as_deref(), Some("B=2"));
    assert_eq!(notices(), Vec::new());
}

#[test]
fn only_ignored_files_qualify() {
    let repo = Repo::new(".env\n");
    repo.commit("README.md", "v1");
    repo.write("README.md", "v2");
    repo.write(".env", "A=1");
    repo.write("notes.txt", "n");
    repo.list(".env\nnotes.txt\nREADME.md\n");

    let wt = repo.create("docs-1");

    assert_eq!(read(&wt, ".env").as_deref(), Some("A=1"));
    assert!(missing(&wt, "notes.txt"));
    assert_eq!(read(&wt, "README.md").as_deref(), Some("v1"));
}

#[test]
fn a_negated_line_excludes_a_file() {
    let repo = Repo::new("config/a.json\nconfig/b.json\n");
    repo.write("config/a.json", "a");
    repo.write("config/b.json", "b");
    repo.list("config/*.json\n!config/b.json\n");

    let wt = repo.create("docs-1");

    assert_eq!(read(&wt, "config/a.json").as_deref(), Some("a"));
    assert!(missing(&wt, "config/b.json"));
}

#[test]
fn a_file_is_taken_once() {
    let repo = Repo::new("*.json\n");
    repo.write("config/a.json", "a");
    repo.list("config/*.json\n");

    let wt = repo.create("docs-1");

    assert_eq!(read(&wt, "config/a.json").as_deref(), Some("a"));
    assert_eq!(notices(), Vec::new());
}

#[test]
fn no_list_copies_nothing() {
    let repo = Repo::new(".env\n");
    repo.write(".env", "A=1");

    let wt = repo.create("docs-1");

    assert!(missing(&wt, ".env"));
    assert_eq!(notices(), Vec::new());
}

#[test]
fn a_listed_ignored_folder_is_copied_whole() {
    let repo = Repo::new(".claude/\n");
    repo.write(".claude/settings.local.json", "{}");
    repo.write(".claude/skills/a.md", "a");
    repo.list(".claude/\n");

    let wt = repo.create("docs-1");

    assert_eq!(
        read(&wt, ".claude/settings.local.json").as_deref(),
        Some("{}")
    );
    assert_eq!(read(&wt, ".claude/skills/a.md").as_deref(), Some("a"));
}

#[track_caller]
fn assert_line_copies(
    gitignore: &str,
    tracked: &[&str],
    files: &[&str],
    line: &str,
    copied: &[&str],
) {
    let repo = Repo::new(gitignore);
    for name in tracked {
        repo.commit(name, "tracked");
    }
    for name in files {
        repo.write(name, name);
    }
    repo.list(&format!("{line}\n"));

    let wt = repo.create("docs-1");

    let got: Vec<&str> = files
        .iter()
        .copied()
        .filter(|name| !missing(&wt, name))
        .collect();
    assert_eq!(got, copied, "line `{line}`");
    assert_eq!(notices(), Vec::new(), "line `{line}`");
}

#[test]
fn lines_that_name_an_ignored_folder_enter_it() {
    let skill_a = ".claude/skills/a.md";
    let skill_b = "tools/.claude/skills/b.md";
    let settings = "packages/a/.claude/settings.local.json";
    let lib = "vendor/lib/a.json";
    let config = "vendor/x/config.json";
    let files = [skill_a, skill_b, settings, lib, config];
    let rows: [(&str, &[&str]); 5] = [
        ("packages/*/.claude/settings.local.json", &[settings]),
        ("**/.claude/skills/*.md", &[skill_a, skill_b]),
        ("vendor/lib/*.json", &[lib]),
        ("/vendor/lib/*.json", &[lib]),
        ("vendor/**/config.json", &[config]),
    ];
    for (line, copied) in rows {
        assert_line_copies(".claude/\nvendor/\n", &[], &files, line, copied);
    }
}

#[test]
fn lines_that_do_not_name_an_ignored_folder_stay_out() {
    let root = ".env";
    let apps = "apps/.env";
    let web = "apps/web/.env";
    let files = [
        root,
        apps,
        web,
        "apps/web/node_modules/pkg/.env",
        "node_modules/.env",
        "node_modules/pkg/config.json",
        "vendor/a/b/config.json",
    ];
    let rows: [(&str, &[&str]); 5] = [
        (".env", &[root, apps, web]),
        ("*/.env", &[apps]),
        ("**/*/config.json", &[]),
        ("apps/**/.env", &[apps, web]),
        ("vendor/**/config.json", &[]),
    ];
    for (line, copied) in rows {
        assert_line_copies(
            ".env\nnode_modules/\nvendor/a/b/\n",
            &["vendor/keep"],
            &files,
            line,
            copied,
        );
    }
}

#[test]
fn other_worktrees_and_repositories_are_left_out() {
    let repo = Repo::new(".worktrees/\ntools/\n");
    repo.create("other-1");
    repo.write("tools/a.txt", "a");
    fs::create_dir(repo.root.join("tools/lib")).unwrap();
    git(&repo.root.join("tools/lib"), &["init", "-q"]);
    repo.write("tools/lib/code.rs", "c");
    repo.list(".worktrees/\ntools/\n");

    let wt = repo.create("docs-1");

    assert_eq!(read(&wt, "tools/a.txt").as_deref(), Some("a"));
    assert!(missing(&wt, ".worktrees"));
    assert!(missing(&wt, "tools/lib"));
    assert_left_out(
        "docs-1",
        &[(".worktrees/", OTHER_REPO), ("tools/lib/", OTHER_REPO)],
    );
}

#[test]
fn an_existing_file_is_kept() {
    let repo = Repo::new("local.json\n");
    repo.branch("nergal/a-1", |root| {
        write(root, "local.json", "branch");
        git(root, &["add", "-f", "local.json"]);
    });
    repo.write("local.json", "mine");
    repo.list("local.json\n");

    let wt = App::new(&repo).open_branch("nergal/a-1");

    assert_eq!(read(&wt, "local.json").as_deref(), Some("branch"));
    assert_left_out("a-1", &[("local.json", EXISTS)]);
}

#[test]
fn a_link_in_the_main_folder_is_not_copied() {
    let repo = Repo::new("CLAUDE.md\n");
    let outside = repo.tmp.path().join("private.md");
    fs::write(&outside, "private").unwrap();
    symlink(&outside, repo.root.join("CLAUDE.md")).unwrap();
    repo.list("CLAUDE.md\n");

    let wt = repo.create("docs-1");

    assert!(missing(&wt, "CLAUDE.md"));
    assert_left_out("docs-1", &[("CLAUDE.md", SYMLINK)]);
}

#[test]
fn a_linked_folder_in_the_branch_does_not_redirect_the_copy() {
    let repo = Repo::new("config/secrets.json\n");
    let outside = repo.tmp.path().join("outside");
    fs::create_dir(&outside).unwrap();
    repo.branch("nergal/a-1", |root| {
        symlink(&outside, root.join("config")).unwrap();
        git(root, &["add", "config"]);
    });
    repo.write("config/secrets.json", "{}");
    repo.list("config/secrets.json\n");

    App::new(&repo).open_branch("nergal/a-1");

    assert_eq!(fs::read_dir(&outside).unwrap().count(), 0);
    assert_left_out("a-1", &[("config/secrets.json", SYMLINK)]);
}

#[test]
fn a_file_in_the_place_of_a_folder_is_kept() {
    let repo = Repo::new("config/\n");
    repo.branch("nergal/a-1", |root| {
        write(root, "config", "branch");
        git(root, &["add", "config"]);
    });
    repo.write("config/secrets.json", "{}");
    repo.list("config/\n");

    let wt = App::new(&repo).open_branch("nergal/a-1");

    assert_eq!(read(&wt, "config").as_deref(), Some("branch"));
    assert_left_out("a-1", &[("config/secrets.json", EXISTS)]);
}

#[test]
fn a_file_the_branch_does_not_ignore_is_not_copied() {
    let repo = Repo::new(".env\n");
    repo.branch("nergal/old-1", |root| {
        write(root, ".gitignore", "");
        git(root, &["add", ".gitignore"]);
    });
    repo.write(".env", "A=1");
    repo.list(".env\n");

    let wt = App::new(&repo).open_branch("nergal/old-1");

    assert!(missing(&wt, ".env"));
    assert_left_out("old-1", &[(".env", "not ignored on this branch")]);
}

#[test]
fn a_linked_list_is_not_read() {
    let repo = Repo::new(".env\n");
    repo.write(".env", "A=1");
    let outside = repo.tmp.path().join("list");
    fs::write(&outside, ".env\n").unwrap();
    symlink(&outside, repo.root.join(LIST)).unwrap();

    let wt = repo.create("docs-1");

    assert!(missing(&wt, ".env"));
    assert_problem("docs-1", ".worktreeinclude is a symbolic link");
}

#[test]
fn permissions_are_kept() {
    let repo = Repo::new(".env\nrun.sh\nsecrets/\n");
    repo.write(".env", "A=1");
    repo.write("run.sh", "#!/bin/sh\n");
    repo.write("secrets/key.txt", "made-up");
    set_mode(&repo.root.join(".env"), 0o600);
    set_mode(&repo.root.join("run.sh"), 0o755);
    set_mode(&repo.root.join("secrets/key.txt"), 0o644);
    set_mode(&repo.root.join("secrets"), 0o700);
    repo.list(".env\nrun.sh\nsecrets/\n");

    let wt = repo.create("docs-1");

    assert!(!missing(&wt, "secrets/key.txt"), "the files are copied");
    assert_eq!(mode(&wt.join(".env")), 0o600);
    assert_eq!(mode(&wt.join("run.sh")), 0o755);
    assert_eq!(mode(&wt.join("secrets/key.txt")), 0o644);
    assert_eq!(mode(&wt.join("secrets")), 0o700);
}

#[test]
fn permissions_are_kept_a_new_file_is_born_private() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().canonicalize().unwrap().join("copy");

    let file = crate::fs_guard::create_private_without_symlinks(&path)
        .expect("the create step returns the new file");

    assert_eq!(file.metadata().unwrap().permissions().mode() & 0o777, 0o600);
}

fn fill(repo: &Repo, folder: &str, count: usize, extension: &str) {
    fs::create_dir_all(repo.root.join(folder)).unwrap();
    for i in 0..count {
        repo.write(&format!("{folder}/f{i}{extension}"), "");
    }
}

fn count_files(folder: &Path) -> usize {
    fs::read_dir(folder).map(|e| e.count()).unwrap_or(0)
}

#[test]
fn a_folder_over_the_file_limit_is_left_out_whole() {
    let repo = Repo::new("node_modules/\n*.env\n");
    fill(&repo, "node_modules", 1_001, "");
    repo.write("z.env", "z");
    repo.list("node_modules/\nz.env\n");

    let wt = repo.create("docs-1");

    assert_eq!(read(&wt, "z.env").as_deref(), Some("z"));
    assert!(missing(&wt, "node_modules"));
    assert_left_out("docs-1", &[("node_modules/", OVER_LIMIT)]);
}

#[test]
fn a_folder_that_git_does_not_ignore_itself_is_one_match() {
    let repo = Repo::new("*.log\n*.env\n");
    fill(&repo, "fixtures", 1_001, ".log");
    repo.write("z.env", "z");
    repo.list("fixtures/\nz.env\n");

    let wt = repo.create("docs-1");

    assert_eq!(read(&wt, "z.env").as_deref(), Some("z"));
    assert!(missing(&wt, "fixtures"));
    assert_left_out("docs-1", &[("fixtures/", OVER_LIMIT)]);
}

#[test]
fn matches_share_one_limit() {
    let repo = Repo::new("a/\nb/\n*.env\n");
    fill(&repo, "a", 600, "");
    fill(&repo, "b", 600, "");
    repo.write("z.env", "z");
    repo.list("a/\nb/\nz.env\n");

    let wt = repo.create("docs-1");

    assert_eq!(count_files(&wt.join("a")), 600);
    assert_eq!(read(&wt, "z.env").as_deref(), Some("z"));
    assert!(missing(&wt, "b"));
    assert_left_out("docs-1", &[("b/", OVER_LIMIT)]);
}

#[test]
fn a_file_over_the_size_limit_is_left_out() {
    let repo = Repo::new("*.sql\n*.env\n");
    fs::File::create(repo.root.join("dump.sql"))
        .unwrap()
        .set_len(268_435_457)
        .unwrap();
    repo.write("z.env", "z");
    repo.list("dump.sql\nz.env\n");

    let wt = repo.create("docs-1");

    assert_eq!(read(&wt, "z.env").as_deref(), Some("z"));
    assert!(missing(&wt, "dump.sql"));
    assert_left_out("docs-1", &[("dump.sql", OVER_LIMIT)]);
}

#[test]
fn an_unreadable_file_does_not_stop_the_rest() {
    // SAFETY: no arguments and no failure mode.
    if unsafe { libc::geteuid() } == 0 {
        return;
    }
    let repo = Repo::new("*.env\n");
    repo.write("a.env", "a");
    repo.write("b.env", "b");
    set_mode(&repo.root.join("a.env"), 0o000);
    repo.list("a.env\nb.env\n");

    let (_, wt, slug) = App::new(&repo).worktree_session("docs");

    assert_eq!(read(&wt, "b.env").as_deref(), Some("b"));
    assert!(missing(&wt, "a.env"));
    assert_left_out(&slug, &[("a.env", "permission denied")]);
}

#[test]
fn git_cannot_list_the_ignored_files() {
    let repo = Repo::new(".env\n");
    repo.write(".env", "A=1");
    repo.list(".env\n");
    fs::write(repo.root.join(".git/index"), "garbage").unwrap();

    let (_, wt, slug) = App::new(&repo).worktree_session("docs");

    assert!(missing(&wt, ".env"));
    assert_problem(&slug, "git could not list the ignored files");
}

#[test]
fn git_cannot_check_the_new_worktree() {
    let repo = Repo::new(".env\n");
    repo.write(".env", "A=1");
    repo.list(".env\n");
    let hook = repo.root.join(".git/hooks/post-checkout");
    fs::write(
        &hook,
        "#!/bin/sh\nprintf garbage > \"$(git rev-parse --git-dir)/index\"\n",
    )
    .unwrap();
    set_mode(&hook, 0o755);

    let (_, wt, slug) = App::new(&repo).worktree_session("docs");

    let index = fs::read_to_string(wt.join(".git")).unwrap();
    let git_dir = index.trim().strip_prefix("gitdir: ").unwrap();
    assert_eq!(
        fs::read(Path::new(git_dir).join("index")).unwrap(),
        b"garbage",
        "the hook ran"
    );
    assert!(missing(&wt, ".env"));
    assert_problem(&slug, "git could not check the new worktree");
}

#[test]
fn the_list_cannot_be_read() {
    let repo = Repo::new(".env\n");
    fs::create_dir(repo.root.join(LIST)).unwrap();

    let (_, _, slug) = App::new(&repo).worktree_session("docs");

    assert_problem(&slug, ".worktreeinclude could not be read");
}

#[test]
fn a_long_notice_is_shortened() {
    let repo = Repo::new("l?\n");
    let outside = repo.tmp.path().join("target");
    fs::write(&outside, "x").unwrap();
    for i in 1..=7 {
        symlink(&outside, repo.root.join(format!("l{i}"))).unwrap();
    }
    repo.list("l?\n");

    repo.create("docs-1");

    let notice = the_notice("docs-1");
    assert_eq!(
        notice.skipped,
        skipped(&[
            ("l1", SYMLINK),
            ("l2", SYMLINK),
            ("l3", SYMLINK),
            ("l4", SYMLINK),
            ("l5", SYMLINK),
        ])
    );
    assert_eq!(notice.total, 7);
}

#[test]
fn the_report_carries_no_content() {
    let repo = Repo::new(".env\n");
    repo.branch("nergal/a-1", |root| {
        write(root, ".env", "TOKEN=made-up-branch");
        git(root, &["add", "-f", ".env"]);
    });
    repo.write(".env", "TOKEN=made-up-123");
    repo.list(".env\n");

    App::new(&repo).open_branch("nergal/a-1");

    let sent = serde_json::to_string(&the_notice("a-1")).unwrap();
    assert!(sent.contains(".env"), "{sent}");
    assert!(!sent.contains("made-up-123"), "{sent}");
}

#[test]
fn each_way_to_create_a_worktree_applies_the_list() {
    let repo = Repo::new(".env\n");
    git(&repo.root, &["branch", "nergal/a-1"]);
    repo.write(".env", "A=1");
    repo.list(".env\n");
    let app = App::new(&repo);

    let (_, by_new_session, _) = app.worktree_session("docs");
    let by_approval = app.approve(&repo);
    let by_branch = app.open_branch("nergal/a-1");

    for (way, wt) in [
        ("new session", by_new_session),
        ("approved request", by_approval),
        ("branch", by_branch),
    ] {
        assert_eq!(read(&wt, ".env").as_deref(), Some("A=1"), "{way}");
    }
}

#[test]
fn an_existing_worktree_is_not_filled_again() {
    let repo = Repo::new(".env\n");
    repo.write(".env", "A=1");
    repo.list(".env\n");
    let existing = repo.root.join(".worktrees/nergal/x-1");
    fs::create_dir_all(&existing).unwrap();

    let wt = repo.create("x-1");

    assert_eq!(wt, existing);
    assert!(missing(&wt, ".env"));
    assert_eq!(notices(), Vec::new());
}

#[test]
fn creating_a_session_does_not_hold_the_window() {
    for (source, command) in [
        (
            include_str!("commands/workspaces_sessions.rs"),
            "create_session",
        ),
        (
            include_str!("linear/mod.rs"),
            "linear_spawn_worktree_with_issue",
        ),
        (
            include_str!("clickup/mod.rs"),
            "clickup_spawn_worktree_with_task",
        ),
        (
            include_str!("mcp/worktree_sessions.rs"),
            "approve_worktree_request",
        ),
    ] {
        let start = source.find(&format!("fn {command}(")).unwrap();
        assert!(
            source[..start].ends_with("pub async "),
            "{command} runs on the main thread"
        );
        let body = &source[start..];
        let body = &body[..body.find("\n}\n").unwrap()];
        assert!(
            body.contains("blocking("),
            "{command} holds an async worker during the copy"
        );
    }
}

#[test]
fn a_worktree_with_copies_is_not_at_risk() {
    let repo = Repo::new(".env\n");
    repo.write(".env", "A=1");
    repo.list(".env\n");

    let wt = repo.create("docs-1");

    assert_eq!(read(&wt, ".env").as_deref(), Some("A=1"));
    assert_eq!(worktree_risks(&wt, &repo.root), Vec::new());
}
