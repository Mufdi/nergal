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
    let (home, managed) = machine_layers();
    first_default_mode(&settings_layers(cwd, home.as_deref(), managed.as_deref()))
}

pub(crate) fn user_config_dir(
    _claude_config_dir: Option<&OsStr>,
    _home: Option<&Path>,
) -> Option<PathBuf> {
    None
}

pub(crate) fn default_mode_without_local_at(
    _cwd: &Path,
    _user_config_dir: Option<&Path>,
    _managed: Option<&Path>,
) -> ConfiguredMode {
    ConfiguredMode::Unset
}

#[cfg(not(test))]
fn machine_layers() -> (Option<PathBuf>, Option<PathBuf>) {
    (dirs::home_dir(), managed_settings_path())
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
