use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorktreeRisk {
    Safe,
    Uncommitted,
    DetachedCommits,
    Submodule,
    Unreadable,
}

/// Only a successful, empty answer from every check is `Safe`.
pub fn worktree_risk(worktree: &Path) -> WorktreeRisk {
    check(worktree).unwrap_or(WorktreeRisk::Unreadable)
}

fn check(worktree: &Path) -> Option<WorktreeRisk> {
    if !worktree.try_exists().ok()? {
        return Some(WorktreeRisk::Safe);
    }
    // Without its `.git`, git answers for the parent repository and reads as clean.
    if super::worktree_pending_delete(worktree) {
        return Some(WorktreeRisk::Unreadable);
    }
    // Ahead of the status, which would report work inside a submodule as a plain change.
    if submodules_hold_work(worktree)? {
        return Some(WorktreeRisk::Submodule);
    }
    if has_changes(worktree)? {
        return Some(WorktreeRisk::Uncommitted);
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
    )?;
    Some(if detached.is_empty() {
        WorktreeRisk::Safe
    } else {
        WorktreeRisk::DetachedCommits
    })
}

fn run(dir: &Path, args: &[&str]) -> Option<Vec<u8>> {
    let out = super::git().args(args).current_dir(dir).output().ok()?;
    out.status.success().then_some(out.stdout)
}

/// The overrides keep user settings and `.gitmodules` from hiding changes.
fn has_changes(dir: &Path) -> Option<bool> {
    let status = run(
        dir,
        &[
            "-c",
            "core.fsmonitor=false",
            "status",
            "--porcelain",
            "--untracked-files=normal",
            "--ignore-submodules=none",
        ],
    )?;
    Some(!status.is_empty())
}

/// Removing a worktree also deletes the git directory of its submodules, with every commit
/// that exists only there.
fn submodules_hold_work(repo: &Path) -> Option<bool> {
    let index = run(repo, &["ls-files", "-s", "-z"])?;
    for entry in index.split(|b| *b == 0) {
        if !entry.starts_with(b"160000 ") {
            continue;
        }
        let (_, path) = std::str::from_utf8(entry).ok()?.split_once('\t')?;
        let folder = repo.join(path);
        if !has_content(&folder)? {
            continue;
        }
        let top = String::from_utf8(run(&folder, &["rev-parse", "--show-toplevel"])?).ok()?;
        // A folder without its own repository answers for the parent, and no status lists its files.
        if Path::new(top.trim_end()).canonicalize().ok()? != folder.canonicalize().ok()? {
            return Some(true);
        }
        let unpublished = run(
            &folder,
            &["rev-list", "-n", "1", "--all", "--not", "--remotes", "--"],
        )?;
        if !unpublished.is_empty() || submodules_hold_work(&folder)? || has_changes(&folder)? {
            return Some(true);
        }
    }
    Some(false)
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
