use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::db::Database;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ResolvedPath {
    pub path: String,
    pub rel: String,
    pub alias: String,
    pub line: Option<u32>,
}

pub fn resolve_terminal_path_in(
    _base: &Path,
    _cwd_hint: Option<&Path>,
    _token: &str,
) -> Option<ResolvedPath> {
    None
}

pub(crate) fn session_base_dir(
    _db: &Database,
    _session_id: &str,
) -> Result<Option<PathBuf>, String> {
    Err("not implemented".into())
}

#[cfg(test)]
#[path = "terminal_links_tests.rs"]
mod tests;
