use std::collections::HashMap;
use std::path::{Path, PathBuf};

use anyhow::Result;

/// One entry per profile directory: sharing an entry is what would leak cookies and
/// storage between workspaces.
pub struct ProfileCache<T> {
    entries: HashMap<PathBuf, T>,
}

impl<T: Clone> ProfileCache<T> {
    pub fn new() -> Self {
        Self {
            entries: HashMap::new(),
        }
    }

    pub fn get_or_create(
        &mut self,
        profile_dir: &Path,
        create: impl FnOnce() -> Result<T>,
    ) -> Result<T> {
        if let Some(known) = self.entries.get(profile_dir) {
            return Ok(known.clone());
        }
        let made = create()?;
        self.entries.insert(profile_dir.to_path_buf(), made.clone());
        Ok(made)
    }
}
