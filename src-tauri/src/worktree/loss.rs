use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// Declaration order is the order the dialogs list the reasons in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WorktreeRisk {
    Uncommitted,
    DetachedCommits,
    Submodule,
    Unreadable,
}

type Risks = BTreeSet<WorktreeRisk>;

/// Every reason removing `worktree` would lose something. Empty only when every check gave a
/// successful, empty answer; a check that cannot be made adds `Unreadable` and removes nothing.
pub fn worktree_risks(worktree: &Path, repo: &Path) -> Vec<WorktreeRisk> {
    let mut risks = Risks::new();
    match worktree.try_exists() {
        Ok(false) => {}
        Ok(true) => {
            check_worktree(worktree, repo, &mut risks);
            if check_nested(worktree, repo, &mut risks).is_none() {
                risks.insert(WorktreeRisk::Unreadable);
            }
        }
        Err(_) => {
            risks.insert(WorktreeRisk::Unreadable);
        }
    }
    risks.into_iter().collect()
}

/// A worktree inside the session folder goes with it, and the status outside does not see it
/// when git ignores the path. The list is flat, so deeper ones are in it too.
fn check_nested(worktree: &Path, repo: &Path, risks: &mut Risks) -> Option<()> {
    let root = worktree.canonicalize().ok()?;
    let listing = String::from_utf8(run(repo, &["worktree", "list", "--porcelain"])?).ok()?;
    for path in listing.lines().filter_map(|l| l.strip_prefix("worktree ")) {
        let nested = match Path::new(path).canonicalize() {
            Ok(nested) => nested,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(_) => {
                if Path::new(path).starts_with(&root) {
                    risks.insert(WorktreeRisk::Unreadable);
                }
                continue;
            }
        };
        if nested != root && nested.starts_with(&root) {
            // Its own set: work in a submodule outside must not narrow the status read here.
            let mut own = Risks::new();
            check_worktree(&nested, repo, &mut own);
            risks.append(&mut own);
        }
    }
    Some(())
}

fn check_worktree(worktree: &Path, repo: &Path, risks: &mut Risks) {
    // An empty answer means nothing until git proves which folder and repository it answers for:
    // without its `.git` it answers for the parent, and a setting or a new repository redirects it.
    if super::worktree_pending_delete(worktree) || !answers_for(worktree, repo) {
        risks.insert(WorktreeRisk::Unreadable);
        return;
    }
    check_submodules(worktree, risks);
    // The status of the worktree would report work inside a submodule a second time.
    let submodules = if risks.contains(&WorktreeRisk::Submodule) {
        "all"
    } else {
        "none"
    };
    match status(worktree, submodules) {
        Some(status) => status.record(WorktreeRisk::Uncommitted, risks),
        None => {
            risks.insert(WorktreeRisk::Unreadable);
        }
    }
    match holds_autostash(worktree) {
        Some(true) => {
            risks.insert(WorktreeRisk::Uncommitted);
        }
        Some(false) => {}
        None => {
            risks.insert(WorktreeRisk::Unreadable);
        }
    }
    let detached = run(
        worktree,
        &[
            "rev-list",
            "-n",
            "1",
            "HEAD",
            "--not",
            "--branches",
            "--tags",
            "--remotes",
            "--",
        ],
    );
    match detached {
        Some(commits) if commits.is_empty() => {}
        Some(_) => {
            risks.insert(WorktreeRisk::DetachedCommits);
        }
        None => {
            risks.insert(WorktreeRisk::Unreadable);
        }
    }
}

fn answers_for(worktree: &Path, repo: &Path) -> bool {
    let same = |a: Option<PathBuf>, b: Option<PathBuf>| a.is_some() && a == b;
    same(
        rev_parse_path(worktree, "--show-toplevel"),
        worktree.canonicalize().ok(),
    ) && same(
        rev_parse_path(worktree, "--git-common-dir"),
        rev_parse_path(repo, "--git-common-dir"),
    )
}

fn rev_parse_path(dir: &Path, what: &str) -> Option<PathBuf> {
    let out = String::from_utf8(run(dir, &["rev-parse", what])?).ok()?;
    dir.join(out.trim_end_matches(['\r', '\n']))
        .canonicalize()
        .ok()
}

fn run(dir: &Path, args: &[&str]) -> Option<Vec<u8>> {
    let out = super::git().args(args).current_dir(dir).output().ok()?;
    out.status.success().then_some(out.stdout)
}

struct Status {
    changed: bool,
    /// Git only warns about a folder it cannot open, and still succeeds.
    warned: bool,
}

impl Status {
    fn record(&self, change: WorktreeRisk, risks: &mut Risks) {
        if self.changed {
            risks.insert(change);
        }
        if self.warned {
            risks.insert(WorktreeRisk::Unreadable);
        }
    }
}

/// The overrides keep user settings and `.gitmodules` from hiding changes.
fn status(dir: &Path, submodules: &str) -> Option<Status> {
    let ignore = format!("--ignore-submodules={submodules}");
    let out = super::git()
        .args([
            "-c",
            "core.fsmonitor=false",
            "status",
            "--porcelain",
            "--untracked-files=normal",
            &ignore,
        ])
        .current_dir(dir)
        .output()
        .ok()?;
    out.status.success().then_some(Status {
        changed: !out.stdout.is_empty(),
        warned: !out.stderr.is_empty(),
    })
}

/// A paused rebase or merge keeps the changes it put aside as a bare id in the git directory,
/// which the removal deletes.
fn holds_autostash(dir: &Path) -> Option<bool> {
    let git_dir = rev_parse_path(dir, "--git-dir")?;
    for name in [
        "rebase-merge/autostash",
        "rebase-apply/autostash",
        "MERGE_AUTOSTASH",
    ] {
        if git_dir.join(name).try_exists().ok()? {
            return Some(true);
        }
    }
    Some(false)
}

/// Removing a worktree also deletes the git directory of its submodules, with every commit
/// that exists only there.
fn check_submodules(repo: &Path, risks: &mut Risks) {
    let Some(index) = run(repo, &["ls-files", "-s", "-z"]) else {
        risks.insert(WorktreeRisk::Unreadable);
        return;
    };
    for entry in index.split(|b| *b == 0) {
        if entry.starts_with(b"160000 ") && check_submodule(repo, entry, risks).is_none() {
            risks.insert(WorktreeRisk::Unreadable);
        }
    }
}

fn check_submodule(repo: &Path, entry: &[u8], risks: &mut Risks) -> Option<()> {
    let (_, path) = std::str::from_utf8(entry).ok()?.split_once('\t')?;
    let folder = repo.join(path);
    if !has_content(&folder)? {
        return Some(());
    }
    // A folder without its own repository answers for the parent, and no status lists its files.
    if rev_parse_path(&folder, "--show-toplevel")? != folder.canonicalize().ok()? {
        risks.insert(WorktreeRisk::Submodule);
        return Some(());
    }
    let unpublished = run(
        &folder,
        &["rev-list", "-n", "1", "--all", "--not", "--remotes", "--"],
    )?;
    if !unpublished.is_empty() || holds_autostash(&folder)? {
        risks.insert(WorktreeRisk::Submodule);
    }
    check_submodules(&folder, risks);
    status(&folder, "none")?.record(WorktreeRisk::Submodule, risks);
    Some(())
}

fn has_content(folder: &Path) -> Option<bool> {
    match std::fs::symlink_metadata(folder) {
        Ok(meta) if meta.is_dir() => match std::fs::read_dir(folder).ok()?.next() {
            Some(entry) => entry.ok().map(|_| true),
            None => Some(false),
        },
        Ok(_) => Some(false),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Some(false),
        Err(_) => None,
    }
}
