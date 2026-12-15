use std::path::{Path, PathBuf};

use super::CtlError;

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

fn not_implemented() -> CtlError {
    CtlError::new("not_implemented", "path confinement is not built yet")
}

pub fn protected_roots_from(_dirs: &ConfinementDirs) -> Vec<PathBuf> {
    Vec::new()
}

pub fn protected_roots() -> Vec<PathBuf> {
    Vec::new()
}

pub fn resolve_confined_with(
    _roots: &[PathBuf],
    _dirs: &ConfinementDirs,
    _root: &Path,
    _rel: &str,
    _mode: Mode,
    _exempt_base: Option<&Path>,
) -> Result<PathBuf, CtlError> {
    Err(not_implemented())
}

pub fn resolve_confined(_root: &Path, _rel: &str, _mode: Mode) -> Result<PathBuf, CtlError> {
    Err(not_implemented())
}

#[cfg(test)]
#[path = "confine_tests.rs"]
mod tests;
