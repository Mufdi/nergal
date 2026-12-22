use std::path::{Path, PathBuf};

use super::CtlError;
use crate::fs_guard::resolve_within_base_strict as resolve_within_base;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfinementDirs {
    pub home: PathBuf,
    pub config_dir: PathBuf,
    pub data_dir: PathBuf,
    pub ipc_dir: PathBuf,
}

impl ConfinementDirs {
    pub fn from_process() -> Self {
        Self {
            home: dirs::home_dir().unwrap_or_default(),
            config_dir: dirs::config_dir().unwrap_or_default().join("nergal"),
            data_dir: dirs::data_dir().unwrap_or_default().join("nergal"),
            ipc_dir: crate::platform::ipc_dir().unwrap_or_default(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Read,
    Write,
}

fn denied(what: &str) -> CtlError {
    CtlError::new("path_denied", what.to_string())
}

fn canonical_or_lexical(path: &Path) -> PathBuf {
    dunce::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

pub fn protected_roots_from(dirs: &ConfinementDirs) -> Vec<PathBuf> {
    let home = &dirs.home;
    [
        dirs.config_dir.clone(),
        dirs.data_dir.clone(),
        dirs.ipc_dir.clone(),
        home.join(".claude"),
        home.join(".codex"),
        home.join(".config"),
        home.join(".ssh"),
        home.join(".gnupg"),
        home.join(".nergal-active"),
    ]
    .iter()
    .filter(|root| !root.as_os_str().is_empty())
    .map(|root| canonical_or_lexical(root))
    .collect()
}

pub fn protected_roots() -> Vec<PathBuf> {
    protected_roots_from(&ConfinementDirs::from_process())
}

const AGENT_CONFIG_DIRS: [&str; 3] = [".claude", ".codex", ".agents"];
const AGENT_CONFIG_FILES: [&str; 5] = [
    "AGENTS.md",
    "AGENTS.override.md",
    "CLAUDE.md",
    "CLAUDE.local.md",
    ".mcp.json",
];

fn first_component(path: &Path) -> Option<&std::ffi::OsStr> {
    path.components().next().map(|c| c.as_os_str())
}

pub(crate) fn is_git_internal(rel: &Path) -> bool {
    rel.components().any(|c| c.as_os_str() == ".git")
}

pub(crate) fn is_agent_config(rel: &Path) -> bool {
    let parts: Vec<String> = rel
        .components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect();
    for (index, part) in parts.iter().enumerate() {
        let in_plans = part == ".claude" && parts.get(index + 1).is_some_and(|p| p == "plans");
        let config_dir = AGENT_CONFIG_DIRS.contains(&part.as_str()) && !in_plans;
        if config_dir || AGENT_CONFIG_FILES.contains(&part.as_str()) {
            return true;
        }
    }
    false
}

pub fn resolve_confined_with(
    roots: &[PathBuf],
    dirs: &ConfinementDirs,
    root: &Path,
    rel: &str,
    mode: Mode,
    exempt_base: Option<&Path>,
) -> Result<PathBuf, CtlError> {
    let target = resolve_within_base(root, rel).map_err(|m| denied(&m))?;
    let canonical_root = canonical_or_lexical(root);

    let claude_root = canonical_or_lexical(&dirs.home.join(".claude"));
    let exempt = exempt_base.map(canonical_or_lexical);
    for protected in roots {
        if !target.starts_with(protected) {
            continue;
        }
        let waived = *protected == claude_root
            && exempt.as_ref().is_some_and(|base| target.starts_with(base));
        if !waived {
            return Err(denied("that path is protected"));
        }
    }

    if mode == Mode::Write {
        let relative = target.strip_prefix(&canonical_root).unwrap_or(&target);
        if is_git_internal(relative) {
            return Err(denied("writing inside .git is not allowed"));
        }
        if is_agent_config(relative) {
            return Err(denied("agent configuration files are read-only for agents"));
        }
        let home = canonical_or_lexical(&dirs.home);
        if home.starts_with(&canonical_root)
            && let Ok(below_home) = target.strip_prefix(&home)
            && first_component(below_home).is_some_and(|c| c.to_string_lossy().starts_with('.'))
        {
            return Err(denied(
                "writing dotfiles in the home directory is not allowed",
            ));
        }
    }
    Ok(target)
}

pub fn resolve_confined(root: &Path, rel: &str, mode: Mode) -> Result<PathBuf, CtlError> {
    resolve_confined_with(
        &protected_roots(),
        &ConfinementDirs::from_process(),
        root,
        rel,
        mode,
        None,
    )
}

#[cfg(test)]
#[path = "confine_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "confine_review_tests.rs"]
mod review_tests;
