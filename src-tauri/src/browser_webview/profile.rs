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

const MAX_WORKSPACE_ID_LEN: usize = 64;

pub fn profile_root(data_dir: &Path) -> PathBuf {
    data_dir.join("browser-profiles")
}

pub fn profile_dir(data_dir: &Path, workspace_id: &str) -> Result<PathBuf, ProfileError> {
    let valid = !workspace_id.is_empty()
        && workspace_id.len() <= MAX_WORKSPACE_ID_LEN
        && workspace_id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
    if !valid {
        return Err(ProfileError::InvalidWorkspaceId);
    }
    Ok(profile_root(data_dir).join(workspace_id))
}

pub fn profile_data_dir() -> Result<PathBuf, ProfileError> {
    profile_data_dir_with(dirs::data_dir())
}

/// The platform directory is the input so the profile root derives from the same
/// value as `ConfinementDirs::data_dir` and the file tools keep refusing it.
pub fn profile_data_dir_with(platform_data_dir: Option<PathBuf>) -> Result<PathBuf, ProfileError> {
    match platform_data_dir {
        Some(base) if base.is_absolute() => Ok(base.join("nergal")),
        _ => Err(ProfileError::NoDataDir),
    }
}

pub fn workspace_for_session(db: &Database, session_id: &str) -> Result<String> {
    db.find_session(session_id)?
        .map(|session| session.workspace_id)
        .ok_or_else(|| anyhow::anyhow!("session {session_id} not found"))
}

/// Cookies and sessions live under the profile, so the profile and the root that holds
/// every profile must not inherit a permissive umask or an older loose mode.
#[cfg(unix)]
pub fn create_private_dir_all(profile_dir: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt};

    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(profile_dir)?;
    let root = profile_dir.parent();
    for dir in [root, Some(profile_dir)].into_iter().flatten() {
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

#[cfg(not(unix))]
pub fn create_private_dir_all(profile_dir: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(profile_dir)
}
