//! Claude Code starts in the `permissions.defaultMode` of its settings when Nergal passes no
//! permission flag, so a session launched with the default preset can still run without prompts
//! before its first hook tells Nergal the mode.

use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ConfiguredMode {
    Set(String),
    Unset,
    Unreadable,
}

impl ConfiguredMode {
    pub(crate) fn skips_approval(&self) -> bool {
        false
    }
}

pub(crate) fn configured_default_mode(cwd: &Path) -> ConfiguredMode {
    let managed = managed_settings_path();
    first_default_mode(&settings_layers(
        cwd,
        dirs::home_dir().as_deref(),
        managed.as_deref(),
    ))
}

fn settings_layers(_cwd: &Path, _home: Option<&Path>, _managed: Option<&Path>) -> Vec<PathBuf> {
    Vec::new()
}

fn first_default_mode(_layers: &[PathBuf]) -> ConfiguredMode {
    ConfiguredMode::Unset
}

fn managed_settings_path() -> Option<PathBuf> {
    None
}

#[cfg(test)]
#[path = "default_mode_tests.rs"]
mod tests;
