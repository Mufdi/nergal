//! Bringing a branch of `origin` to a local branch without losing commits.

use std::path::{Component, Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, Result, bail};

use super::git;

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum FetchError {
    NoSuchBranch,
    TimedOut,
    Failed(String),
}

/// Fetches `branch` of `origin` into its tracking ref. The caller has validated the name.
pub(crate) fn fetch(repo: &Path, branch: &str, limit: Duration) -> Result<(), FetchError> {
    let refspec = format!("+refs/heads/{branch}:refs/remotes/origin/{branch}");
    let args = [
        "fetch",
        "--no-tags",
        "--no-recurse-submodules",
        "origin",
        refspec.as_str(),
    ];
    let (success, stderr) = run_fetch(repo, &args, limit)?;
    if success {
        return Ok(());
    }
    if stderr.contains("couldn't find remote ref") {
        return Err(FetchError::NoSuchBranch);
    }
    Err(FetchError::Failed(failure_line(&stderr).to_string()))
}

/// A server can print notices before the error.
fn failure_line(stderr: &str) -> &str {
    let lines = || {
        stderr
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
    };
    lines()
        .find(|line| line.starts_with("fatal:") || line.starts_with("error:"))
        .or_else(|| lines().next())
        .unwrap_or("git fetch failed")
}

#[cfg(target_os = "linux")]
fn run_fetch(repo: &Path, args: &[&str], limit: Duration) -> Result<(bool, String), FetchError> {
    let guard = super::current_no_prompt();
    let mut env = super::no_prompt_env(guard.as_ref());
    // The missing-branch answer is told apart by its English text.
    env.push(("LC_ALL".to_string(), "C".to_string()));
    let args: Vec<std::ffi::OsString> = args.iter().map(std::ffi::OsString::from).collect();
    let extras = super::reclaim::RunExtras {
        cwd: Some(repo),
        env: &env,
        head_cap: super::GH_HEAD_BYTES,
        detach: true,
    };
    let finished =
        super::reclaim::run_limited_with(Path::new("git"), &args, limit, false, || {}, &extras)
            .map_err(|e| FetchError::Failed(e.to_string()))?;
    match finished.status {
        Some(status) => Ok((status.success(), finished.stderr_head)),
        None => Err(FetchError::TimedOut),
    }
}

#[cfg(not(target_os = "linux"))]
fn run_fetch(repo: &Path, args: &[&str], _limit: Duration) -> Result<(bool, String), FetchError> {
    let out = git()
        .args(args)
        .env("LC_ALL", "C")
        .current_dir(repo)
        .output()
        .map_err(|e| FetchError::Failed(e.to_string()))?;
    Ok((
        out.status.success(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    ))
}

fn run(repo: &Path, args: &[&str]) -> Result<std::process::Output> {
    git()
        .args(args)
        .current_dir(repo)
        .output()
        .with_context(|| format!("failed to execute git {}", args[0]))
}

fn run_ok(repo: &Path, args: &[&str]) -> Result<String> {
    let out = run(repo, args)?;
    if !out.status.success() {
        bail!(
            "git {} failed: {}",
            args[0],
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

pub(crate) fn tracking_tip(repo: &Path, branch: &str) -> Result<String> {
    let full = format!("refs/remotes/origin/{branch}^{{commit}}");
    run_ok(repo, &["rev-parse", "--verify", &full])
}

/// git's exit code: 0 yes, 1 no, anything else could not tell.
fn ancestry(repo: &Path, ancestor: &str, descendant: &str) -> Result<Option<i32>> {
    let out = run(repo, &["merge-base", "--is-ancestor", ancestor, descendant])?;
    Ok(out.status.code())
}

/// An unknown commit is not on the branch either.
pub(crate) fn contains_commit(repo: &Path, tip: &str, commit: &str) -> Result<bool> {
    Ok(ancestry(repo, commit, tip)? == Some(0))
}

pub(crate) fn is_ancestor(repo: &Path, ancestor: &str, descendant: &str) -> Result<bool> {
    match ancestry(repo, ancestor, descendant)? {
        Some(0) => Ok(true),
        Some(1) => Ok(false),
        _ => bail!("could not compare {ancestor} with {descendant}"),
    }
}

pub(crate) fn create_branch(repo: &Path, branch: &str, sha: &str) -> Result<()> {
    // `--track` fails on a single-branch clone, so the upstream is written by the caller.
    run_ok(repo, &["branch", "--no-track", branch, sha]).map(drop)
}

/// A relative `core.hooksPath` resolves inside each worktree, so the branch brings its own hooks.
fn branch_hooks_folder(repo: &Path) -> Result<Option<PathBuf>> {
    let out = run(repo, &["config", "--type=path", "--get", "core.hooksPath"])?;
    match out.status.code() {
        Some(0) => {}
        Some(1) => return Ok(None),
        _ => bail!(
            "git config failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ),
    }
    Ok(inside_worktree(Path::new(
        String::from_utf8_lossy(&out.stdout).trim(),
    )))
}

fn inside_worktree(path: &Path) -> Option<PathBuf> {
    let mut inside = PathBuf::new();
    for part in path.components() {
        match part {
            Component::Normal(name) => inside.push(name),
            Component::CurDir => {}
            Component::ParentDir => {
                if !inside.pop() {
                    return None;
                }
            }
            Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    (!inside.as_os_str().is_empty()).then_some(inside)
}

/// The files that `tip` changes, against the commit it shares with the main checkout, and that
/// git or the agent runs on its own: hooks, and the agent's project configuration.
pub(crate) fn launch_files(repo: &Path, tip: &str) -> Result<Vec<String>> {
    let shared = run(repo, &["merge-base", "HEAD", tip])?;
    let base = match shared.status.code() {
        Some(0) => String::from_utf8_lossy(&shared.stdout).trim().to_string(),
        Some(1) => "HEAD".to_string(),
        _ => bail!("could not compare {tip} with the main checkout"),
    };
    let hooks = branch_hooks_folder(repo)?.map(|p| p.to_string_lossy().into_owned());
    let mut args = vec![
        "--literal-pathspecs",
        "diff-tree",
        "-r",
        "-z",
        "--name-only",
        "--no-renames",
        base.as_str(),
        tip,
        "--",
        ".claude",
        ".mcp.json",
    ];
    args.extend(hooks.as_deref());
    let out = run(repo, &args)?;
    if !out.status.success() {
        bail!(
            "git diff-tree failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    Ok(String::from_utf8_lossy(&out.stdout)
        .split('\0')
        .filter(|name| !name.is_empty())
        .map(str::to_string)
        .collect())
}

/// Moves the branch only if it is still at `old`.
pub(crate) fn move_branch(repo: &Path, branch: &str, new: &str, old: &str) -> Result<()> {
    let full = format!("refs/heads/{branch}");
    run_ok(repo, &["update-ref", "--no-deref", &full, new, old]).map(drop)
}

pub(crate) fn config_value(repo: &Path, key: &str) -> Result<Option<String>> {
    let out = run(repo, &["config", "--get", key])?;
    match out.status.code() {
        Some(0) => Ok(Some(
            String::from_utf8_lossy(&out.stdout).trim().to_string(),
        )),
        Some(1) => Ok(None),
        _ => bail!(
            "git config failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ),
    }
}

pub(crate) fn set_config(repo: &Path, key: &str, value: &str) -> Result<()> {
    run_ok(repo, &["config", "--local", key, value]).map(drop)
}

pub(crate) fn unset_config(repo: &Path, key: &str) -> Result<()> {
    run_ok(repo, &["config", "--local", "--unset-all", key]).map(drop)
}

#[cfg(test)]
mod tests {
    use super::{failure_line, inside_worktree};
    use std::path::{Path, PathBuf};

    #[test]
    fn a_server_notice_does_not_hide_the_fetch_error() {
        let stderr = "** WARNING: server notice\n\nerror: cannot lock ref 'refs/x'\n";
        assert_eq!(failure_line(stderr), "error: cannot lock ref 'refs/x'");
        assert_eq!(failure_line("\nssh: no route\n"), "ssh: no route");
        assert_eq!(failure_line(""), "git fetch failed");
    }

    #[test]
    fn only_a_hooks_path_inside_the_worktree_belongs_to_the_branch() {
        let inside = |p: &str| inside_worktree(Path::new(p));
        assert_eq!(inside(".githooks"), Some(PathBuf::from(".githooks")));
        assert_eq!(inside("./a/../.husky/"), Some(PathBuf::from(".husky")));
        assert_eq!(inside("/srv/hooks"), None);
        assert_eq!(inside("../hooks"), None);
        assert_eq!(inside(""), None);
    }
}
