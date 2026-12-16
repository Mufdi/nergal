use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use super::error::ToolError;
use super::tools::MAX_PATHS;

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

pub struct RealFiles;

impl FileProbe for RealFiles {
    fn canonicalize(&self, path: &Path) -> io::Result<PathBuf> {
        dunce::canonicalize(path)
    }

    fn metadata(&self, path: &Path) -> io::Result<FileMeta> {
        let meta = std::fs::metadata(path)?;
        Ok(FileMeta {
            is_file: meta.is_file(),
            len: meta.len(),
        })
    }

    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        std::fs::read(path)
    }
}

/// Resolves every path through `fs` first and checks the canonical result, so a symlink or a
/// `..` cannot reach a protected root. The canonical paths are the ones armed and attached.
pub fn validate_paths(
    paths: &[String],
    protected_roots: &[PathBuf],
    fs: &dyn FileProbe,
) -> Result<Vec<PathBuf>, ToolError> {
    if !(1..=MAX_PATHS).contains(&paths.len()) {
        return Err(ToolError::invalid_args(format!(
            "`paths` must hold 1 to {MAX_PATHS} entries"
        )));
    }
    let mut canonical = Vec::with_capacity(paths.len());
    for raw in paths {
        let path = Path::new(raw);
        if !path.is_absolute() {
            return Err(ToolError::invalid_args(format!(
                "`{raw}` is not an absolute path"
            )));
        }
        let resolved = fs.canonicalize(path).map_err(|_| {
            ToolError::invalid_args(format!("`{raw}` does not exist or cannot be read"))
        })?;
        if protected_roots
            .iter()
            .any(|root| resolved.starts_with(root))
        {
            return Err(ToolError::path_not_allowed(format!(
                "`{raw}` is inside a folder the browser tools never read"
            )));
        }
        let meta = fs
            .metadata(&resolved)
            .map_err(|_| ToolError::invalid_args(format!("`{raw}` cannot be read")))?;
        if !meta.is_file {
            return Err(ToolError::invalid_args(format!(
                "`{raw}` is not a regular file"
            )));
        }
        if meta.len > MAX_FILE_BYTES {
            return Err(ToolError::invalid_args(format!(
                "`{raw}` is larger than {} MiB",
                MAX_FILE_BYTES / (1024 * 1024)
            )));
        }
        canonical.push(resolved);
    }
    Ok(canonical)
}

#[derive(Default)]
pub struct ChooserArms {
    arms: Mutex<HashMap<String, (Vec<PathBuf>, Instant)>>,
}

impl ChooserArms {
    pub fn new() -> Self {
        Self::default()
    }

    fn with<T>(
        &self,
        update: impl FnOnce(&mut HashMap<String, (Vec<PathBuf>, Instant)>) -> T,
    ) -> T {
        update(&mut self.arms.lock().unwrap_or_else(PoisonError::into_inner))
    }

    pub fn arm(&self, tab: &str, paths: Vec<PathBuf>, now: Instant) {
        self.with(|arms| arms.insert(tab.to_string(), (paths, now)));
    }

    pub fn is_armed(&self, tab: &str, now: Instant) -> bool {
        self.with(|arms| {
            arms.get(tab)
                .is_some_and(|(_, at)| now.saturating_duration_since(*at) < CHOOSER_TTL)
        })
    }

    /// Takes the arm, so one upload answers one chooser.
    pub fn take(&self, tab: &str, now: Instant) -> Option<Vec<PathBuf>> {
        self.with(|arms| {
            let (paths, at) = arms.remove(tab)?;
            (now.saturating_duration_since(at) < CHOOSER_TTL).then_some(paths)
        })
    }

    pub fn clear(&self, tab: &str) {
        self.with(|arms| arms.remove(tab));
    }

    pub fn clear_all(&self) {
        self.with(HashMap::clear);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChooserDecision {
    Handled(Vec<PathBuf>),
    Native,
}

/// Handled only for an armed tab while the permission is on; an unarmed chooser is the user's.
pub fn chooser_decision(
    arms: &ChooserArms,
    tab: &str,
    access_on: bool,
    now: Instant,
) -> ChooserDecision {
    if !access_on {
        return ChooserDecision::Native;
    }
    match arms.take(tab, now) {
        Some(paths) => ChooserDecision::Handled(paths),
        None => ChooserDecision::Native,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FallbackFile {
    pub path: PathBuf,
    pub name: String,
    pub mime: &'static str,
    pub len: u64,
}

/// The `DataTransfer` fallback sends the bytes through the engine call, so it is bounded.
pub fn fallback_plan(files: &[(PathBuf, u64)]) -> Result<Vec<FallbackFile>, ToolError> {
    let total: u64 = files.iter().map(|(_, len)| len).sum();
    if total > FALLBACK_MAX_BYTES {
        return Err(ToolError::no_file_chooser(format!(
            "the page opened no file chooser and the files total more than {} MiB, the most the fallback attaches",
            FALLBACK_MAX_BYTES / (1024 * 1024)
        )));
    }
    Ok(files
        .iter()
        .map(|(path, len)| FallbackFile {
            path: path.clone(),
            name: path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default(),
            mime: mime_of(path),
            len: *len,
        })
        .collect())
}

fn mime_of(path: &Path) -> &'static str {
    let extension = path
        .extension()
        .map(|ext| ext.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    match extension.as_str() {
        "pdf" => "application/pdf",
        "txt" | "log" => "text/plain",
        "csv" => "text/csv",
        "html" | "htm" => "text/html",
        "json" => "application/json",
        "xml" => "application/xml",
        "zip" => "application/zip",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "mp3" => "audio/mpeg",
        "mp4" => "video/mp4",
        "doc" => "application/msword",
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "xls" => "application/vnd.ms-excel",
        "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        _ => "application/octet-stream",
    }
}
