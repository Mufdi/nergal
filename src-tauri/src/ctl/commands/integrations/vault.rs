use std::path::{Component, Path, PathBuf};

use crate::ctl::CtlError;
use crate::ctl::confine::{self, ConfinementDirs, Mode};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Note,
    Folder,
}

fn denied(message: impl Into<String>) -> CtlError {
    CtlError::new("path_denied", message)
}

fn canonical_or_lexical(path: &Path) -> PathBuf {
    dunce::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

fn dot_entry_below_home(dirs: &ConfinementDirs, path: &Path) -> bool {
    let home = canonical_or_lexical(&dirs.home);
    path.strip_prefix(&home)
        .ok()
        .and_then(|below| below.components().next())
        .is_some_and(|first| first.as_os_str().to_string_lossy().starts_with('.'))
}

pub(super) enum RootProblem {
    ProtectedFolder,
    HiddenInHome,
}

/// A root that is, holds or sits under a protected folder would let a command reach agent or
/// credential files, and `$HOME` itself holds all of them.
pub(super) fn root_problem(dirs: &ConfinementDirs, canonical: &Path) -> Option<RootProblem> {
    for protected in confine::protected_roots_from(dirs) {
        if canonical.starts_with(&protected) || protected.starts_with(canonical) {
            return Some(RootProblem::ProtectedFolder);
        }
    }
    dot_entry_below_home(dirs, canonical).then_some(RootProblem::HiddenInHome)
}

pub(super) fn check_root(dirs: &ConfinementDirs, root: &Path) -> Result<PathBuf, CtlError> {
    let canonical = dunce::canonicalize(root)
        .map_err(|_| denied("the vault folder does not exist or cannot be read"))?;
    match root_problem(dirs, &canonical) {
        Some(RootProblem::ProtectedFolder) => {
            Err(denied("the vault folder overlaps a protected folder"))
        }
        Some(RootProblem::HiddenInHome) => Err(denied(
            "a vault folder inside a hidden entry of the home directory is not allowed",
        )),
        None => Ok(canonical),
    }
}

/// Callers use the returned canonical path and never join the raw input again.
pub(super) fn resolve(
    dirs: &ConfinementDirs,
    vault_root: &Path,
    path: &str,
    mode: Mode,
    kind: Kind,
) -> Result<PathBuf, CtlError> {
    let canonical_root = check_root(dirs, vault_root)?;
    let roots = confine::protected_roots_from(dirs);
    let target = confine::resolve_confined_with(&roots, dirs, vault_root, path, mode, None)?;
    let relative = target
        .strip_prefix(&canonical_root)
        .map_err(|_| denied("path escapes the vault"))?;
    if relative.components().any(|part| match part {
        Component::Normal(name) => name == ".obsidian" || name == ".git",
        _ => false,
    }) {
        return Err(denied("the .obsidian and .git folders are not notes"));
    }
    if kind == Kind::Note {
        let markdown = target
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("md"));
        if !markdown {
            return Err(denied("only Markdown notes (.md) can be used"));
        }
    }
    Ok(target)
}

pub(super) fn check_relative_subdir(value: &str) -> Result<(), CtlError> {
    let path = Path::new(value.trim());
    if path.is_absolute() || value.trim_start().starts_with('/') {
        return Err(denied("must be relative to the vault folder"));
    }
    for part in path.components() {
        match part {
            Component::ParentDir => return Err(denied("must not contain `..`")),
            Component::Normal(name) if name == ".obsidian" || name == ".git" => {
                return Err(denied("the .obsidian and .git folders are not allowed"));
            }
            Component::Normal(_) | Component::CurDir => {}
            _ => return Err(denied("must be relative to the vault folder")),
        }
    }
    Ok(())
}
