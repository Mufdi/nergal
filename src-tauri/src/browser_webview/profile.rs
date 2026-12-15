use std::path::{Path, PathBuf};

use anyhow::Result;

use crate::db::Database;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ProfileError {
    #[error("workspace id is not a valid profile name")]
    InvalidWorkspaceId,
    #[error("the user data directory is unavailable")]
    NoDataDir,
}

pub fn profile_root(data_dir: &Path) -> PathBuf {
    data_dir.to_path_buf()
}

pub fn profile_dir(data_dir: &Path, _workspace_id: &str) -> Result<PathBuf, ProfileError> {
    Ok(data_dir.to_path_buf())
}

pub fn profile_data_dir() -> Result<PathBuf, ProfileError> {
    profile_data_dir_with(dirs::data_dir())
}

pub fn profile_data_dir_with(_platform_data_dir: Option<PathBuf>) -> Result<PathBuf, ProfileError> {
    Ok(PathBuf::new())
}

pub fn workspace_for_session(_db: &Database, _session_id: &str) -> Result<String> {
    anyhow::bail!("not implemented")
}
