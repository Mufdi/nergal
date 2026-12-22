//! Claude Code starts in the `permissions.defaultMode` of its settings when Nergal passes no
//! permission flag, so a session launched with the default preset can still run without prompts
//! before its first hook tells Nergal the mode.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ConfiguredMode {
    Set(String),
    Unset,
    Unreadable,
}

impl ConfiguredMode {
    pub(crate) fn skips_approval(&self) -> bool {
        match self {
            Self::Set(mode) => matches!(mode.as_str(), "auto" | "bypassPermissions"),
            Self::Unset => false,
            Self::Unreadable => true,
        }
    }
}

pub(crate) fn configured_default_mode(cwd: &Path) -> ConfiguredMode {
    let (user_dir, managed) = machine_layers();
    let mut layers = settings_layers(cwd, None, managed.as_deref());
    layers.extend(user_dir.map(|dir| dir.join("settings.json")));
    first_default_mode(&layers)
}

pub(crate) fn user_config_dir(
    claude_config_dir: Option<&OsStr>,
    home: Option<&Path>,
) -> Option<PathBuf> {
    match claude_config_dir {
        Some(dir) if !dir.is_empty() => Some(PathBuf::from(dir)),
        _ => home.map(|home| home.join(".claude")),
    }
}

/// A new worktree starts without the repository's gitignored `settings.local.json`, so only
/// the checked-in, user and managed layers apply to it.
pub(crate) fn default_mode_without_local_at(
    cwd: &Path,
    user_config_dir: Option<&Path>,
    managed: Option<&Path>,
) -> ConfiguredMode {
    let mut layers: Vec<PathBuf> = managed.map(Path::to_path_buf).into_iter().collect();
    layers.push(cwd.join(".claude/settings.json"));
    layers.extend(user_config_dir.map(|dir| dir.join("settings.json")));
    first_default_mode(&layers)
}

pub(crate) fn configured_default_mode_without_local(cwd: &Path) -> ConfiguredMode {
    let (user_dir, managed) = machine_layers();
    default_mode_without_local_at(cwd, user_dir.as_deref(), managed.as_deref())
}

#[cfg(not(test))]
fn machine_layers() -> (Option<PathBuf>, Option<PathBuf>) {
    let user_dir = user_config_dir(
        std::env::var_os("CLAUDE_CONFIG_DIR").as_deref(),
        dirs::home_dir().as_deref(),
    );
    (user_dir, managed_settings_path())
}

/// The developer's own Claude settings would otherwise decide the outcome of every test that
/// reaches a precheck.
#[cfg(test)]
fn machine_layers() -> (Option<PathBuf>, Option<PathBuf>) {
    (None, None)
}

fn settings_layers(cwd: &Path, home: Option<&Path>, managed: Option<&Path>) -> Vec<PathBuf> {
    let mut layers: Vec<PathBuf> = managed.map(Path::to_path_buf).into_iter().collect();
    layers.push(cwd.join(".claude/settings.local.json"));
    layers.push(cwd.join(".claude/settings.json"));
    layers.extend(home.map(|home| home.join(".claude/settings.json")));
    layers
}

fn first_default_mode(layers: &[PathBuf]) -> ConfiguredMode {
    for path in layers {
        let raw = match std::fs::read_to_string(path) {
            Ok(raw) => raw,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(_) => return ConfiguredMode::Unreadable,
        };
        let Ok(value) = serde_json::from_str::<serde_json::Value>(&raw) else {
            return ConfiguredMode::Unreadable;
        };
        match value.get("permissions").and_then(|p| p.get("defaultMode")) {
            None => continue,
            Some(serde_json::Value::String(mode)) => return ConfiguredMode::Set(mode.clone()),
            Some(_) => return ConfiguredMode::Unreadable,
        }
    }
    ConfiguredMode::Unset
}

#[cfg(target_os = "linux")]
#[cfg_attr(test, allow(dead_code))]
fn managed_settings_path() -> Option<PathBuf> {
    Some(PathBuf::from("/etc/claude-code/managed-settings.json"))
}

#[cfg(target_os = "macos")]
#[cfg_attr(test, allow(dead_code))]
fn managed_settings_path() -> Option<PathBuf> {
    Some(PathBuf::from(
        "/Library/Application Support/ClaudeCode/managed-settings.json",
    ))
}

#[cfg(windows)]
#[cfg_attr(test, allow(dead_code))]
fn managed_settings_path() -> Option<PathBuf> {
    Some(PathBuf::from(
        r"C:\Program Files\ClaudeCode\managed-settings.json",
    ))
}

#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
#[cfg_attr(test, allow(dead_code))]
fn managed_settings_path() -> Option<PathBuf> {
    None
}

#[cfg(test)]
#[path = "default_mode_tests.rs"]
mod tests;
