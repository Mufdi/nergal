use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use super::error::ToolError;

pub const CHOOSER_TTL: Duration = Duration::from_secs(10);
pub const MAX_FILE_BYTES: u64 = 50 * 1024 * 1024;
pub const FALLBACK_MAX_BYTES: u64 = 5 * 1024 * 1024;
pub const CHOOSER_WAIT: Duration = Duration::from_millis(1500);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileMeta {
    pub is_file: bool,
    pub len: u64,
}

/// The seam over the filesystem, so symlinks and `..` can be modelled without touching a disk.
pub trait FileProbe: Send + Sync {
    fn canonicalize(&self, path: &Path) -> io::Result<PathBuf>;
    fn metadata(&self, path: &Path) -> io::Result<FileMeta>;
    fn read(&self, path: &Path) -> io::Result<Vec<u8>>;
}

pub struct NoFiles;

impl FileProbe for NoFiles {
    fn canonicalize(&self, _path: &Path) -> io::Result<PathBuf> {
        Err(io::ErrorKind::NotFound.into())
    }

    fn metadata(&self, _path: &Path) -> io::Result<FileMeta> {
        Err(io::ErrorKind::NotFound.into())
    }

    fn read(&self, _path: &Path) -> io::Result<Vec<u8>> {
        Err(io::ErrorKind::NotFound.into())
    }
}

pub fn validate_paths(
    _paths: &[String],
    _protected_roots: &[PathBuf],
    _fs: &dyn FileProbe,
) -> Result<Vec<PathBuf>, ToolError> {
    Ok(Vec::new())
}

#[derive(Default)]
pub struct ChooserArms;

impl ChooserArms {
    pub fn new() -> Self {
        Self
    }

    pub fn arm(&self, _tab: &str, _paths: Vec<PathBuf>, _now: Instant) {}

    pub fn is_armed(&self, _tab: &str, _now: Instant) -> bool {
        false
    }

    pub fn take(&self, _tab: &str, _now: Instant) -> Option<Vec<PathBuf>> {
        None
    }

    pub fn clear(&self, _tab: &str) {}
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChooserDecision {
    Handled(Vec<PathBuf>),
    Native,
}

pub fn chooser_decision(
    _arms: &ChooserArms,
    _tab: &str,
    _access_on: bool,
    _now: Instant,
) -> ChooserDecision {
    ChooserDecision::Native
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FallbackFile {
    pub path: PathBuf,
    pub name: String,
    pub mime: &'static str,
    pub len: u64,
}

pub fn fallback_plan(_files: &[(PathBuf, u64)]) -> Result<Vec<FallbackFile>, ToolError> {
    Ok(Vec::new())
}
