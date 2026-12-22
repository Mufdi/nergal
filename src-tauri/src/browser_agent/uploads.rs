use std::collections::HashMap;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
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

    /// The one read of a validated path: a real probe opens the file once, refuses a symlink and
    /// checks the size on the open descriptor, so nothing swapped in after the validation is read.
    fn read_bounded(&self, path: &Path, limit: u64) -> io::Result<Vec<u8>> {
        let meta = self.metadata(path)?;
        if !meta.is_file || meta.len > limit {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let bytes = self.read(path)?;
        if bytes.len() as u64 > limit {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        Ok(bytes)
    }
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

    fn read_bounded(&self, path: &Path, limit: u64) -> io::Result<Vec<u8>> {
        let file = open_without_symlinks(path)?;
        refuse_pseudo_filesystem(&file)?;
        let meta = file.metadata()?;
        if !meta.is_file() || meta.len() > limit {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let mut bytes = Vec::with_capacity(usize::try_from(meta.len()).unwrap_or(0));
        file.take(limit.saturating_add(1)).read_to_end(&mut bytes)?;
        if bytes.len() as u64 > limit {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        Ok(bytes)
    }
}

#[cfg(target_os = "linux")]
#[repr(C)]
struct OpenHow {
    flags: u64,
    mode: u64,
    resolve: u64,
}

/// `RESOLVE_NO_SYMLINKS` refuses a link in any component, not only the last. `O_NONBLOCK` keeps a
/// FIFO swapped in for the file from blocking the open; the caller's `fstat` then refuses it.
#[cfg(target_os = "linux")]
fn open_without_symlinks(path: &Path) -> io::Result<std::fs::File> {
    use std::ffi::CString;
    use std::os::fd::FromRawFd;
    use std::os::unix::ffi::OsStrExt;

    let c_path = CString::new(path.as_os_str().as_bytes())
        .map_err(|_| io::Error::from(io::ErrorKind::InvalidInput))?;
    let how = OpenHow {
        flags: (libc::O_RDONLY | libc::O_CLOEXEC | libc::O_NONBLOCK | libc::O_NOCTTY) as u64,
        mode: 0,
        resolve: libc::RESOLVE_NO_SYMLINKS,
    };
    // SAFETY: `c_path` is a NUL-terminated string and `how` a live struct of the size passed.
    let fd = unsafe {
        libc::syscall(
            libc::SYS_openat2,
            libc::AT_FDCWD,
            c_path.as_ptr(),
            &how as *const OpenHow,
            std::mem::size_of::<OpenHow>(),
        )
    };
    if fd >= 0 {
        // SAFETY: the kernel returned a fresh descriptor that nothing else owns.
        return Ok(unsafe { std::fs::File::from_raw_fd(fd as i32) });
    }
    let error = io::Error::last_os_error();
    if error.raw_os_error() == Some(libc::ENOSYS) {
        return open_by_walk(path);
    }
    Err(error)
}

#[cfg(all(unix, not(target_os = "linux")))]
fn open_without_symlinks(path: &Path) -> io::Result<std::fs::File> {
    open_by_walk(path)
}

#[cfg(not(unix))]
fn open_without_symlinks(path: &Path) -> io::Result<std::fs::File> {
    std::fs::File::open(path)
}

/// Without `openat2`, `O_NOFOLLOW` alone guards only the last component, so each parent is opened
/// as a directory without following links, from `/`, and a parent swapped for a link fails the walk.
#[cfg(unix)]
pub(crate) fn open_by_walk(path: &Path) -> io::Result<std::fs::File> {
    use std::ffi::CString;
    use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
    use std::os::unix::ffi::OsStrExt;
    use std::path::Component;

    fn open_at(dir: libc::c_int, name: &[u8], flags: libc::c_int) -> io::Result<OwnedFd> {
        let c_name =
            CString::new(name).map_err(|_| io::Error::from(io::ErrorKind::InvalidInput))?;
        // SAFETY: `c_name` is NUL-terminated and `dir` is `AT_FDCWD` or a descriptor owned by the caller.
        let fd = unsafe { libc::openat(dir, c_name.as_ptr(), flags) };
        if fd < 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: `openat` returned a fresh descriptor that nothing else owns.
        Ok(unsafe { OwnedFd::from_raw_fd(fd) })
    }

    let mut names = Vec::new();
    for component in path.components() {
        match component {
            Component::RootDir => {}
            Component::Normal(name) => names.push(name),
            _ => return Err(io::ErrorKind::InvalidInput.into()),
        }
    }
    let (last, parents) = names
        .split_last()
        .ok_or_else(|| io::Error::from(io::ErrorKind::InvalidInput))?;
    let directory = libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC;
    let mut dir = open_at(libc::AT_FDCWD, b"/", directory)?;
    for name in parents {
        dir = open_at(dir.as_raw_fd(), name.as_bytes(), directory)?;
    }
    let file = open_at(
        dir.as_raw_fd(),
        last.as_bytes(),
        libc::O_RDONLY | libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_NOCTTY | libc::O_CLOEXEC,
    )?;
    Ok(std::fs::File::from(file))
}

#[derive(Debug)]
struct PseudoFilesystem;

impl std::fmt::Display for PseudoFilesystem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("a pseudo filesystem")
    }
}

impl std::error::Error for PseudoFilesystem {}

pub fn is_pseudo_fs_error(error: &io::Error) -> bool {
    error
        .get_ref()
        .is_some_and(|inner| inner.is::<PseudoFilesystem>())
}

/// `/proc/<pid>/environ` reports a size of 0 and reads another process's environment, so the size
/// check cannot catch it; the filesystem of the open descriptor decides, wherever it is mounted.
#[cfg(target_os = "linux")]
fn refuse_pseudo_filesystem(file: &std::fs::File) -> io::Result<()> {
    use std::os::fd::AsRawFd;

    const PSEUDO_MAGICS: [u64; 8] = [
        0x9fa0,      // proc
        0x6265_6572, // sysfs
        0x1cd1,      // devpts
        0x6462_6720, // debugfs
        0x7472_6163, // tracefs
        0x7363_6673, // securityfs
        0x0027_e0eb, // cgroup
        0x6367_7270, // cgroup2
    ];
    let mut stat = std::mem::MaybeUninit::<libc::statfs>::uninit();
    // SAFETY: the descriptor is open and `stat` is a live buffer of the size the call fills.
    if unsafe { libc::fstatfs(file.as_raw_fd(), stat.as_mut_ptr()) } != 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: `fstatfs` returned 0, so it filled the struct.
    let kind = unsafe { stat.assume_init() }.f_type as u64;
    if PSEUDO_MAGICS.contains(&kind) {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            PseudoFilesystem,
        ));
    }
    Ok(())
}

#[cfg(not(target_os = "linux"))]
fn refuse_pseudo_filesystem(_file: &std::fs::File) -> io::Result<()> {
    Ok(())
}

const PSEUDO_ROOTS: [&str; 3] = ["/proc", "/sys", "/dev"];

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
        if resolved.to_str().is_none() {
            return Err(ToolError::invalid_args(format!(
                "`{raw}` is not a valid UTF-8 path, which the browser cannot attach"
            )));
        }
        if protected_roots
            .iter()
            .any(|root| resolved.starts_with(root))
            || PSEUDO_ROOTS.iter().any(|root| resolved.starts_with(root))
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
struct ArmState {
    arms: HashMap<String, (Vec<PathBuf>, Instant)>,
    answered: HashMap<String, usize>,
}

#[derive(Default)]
pub struct ChooserArms {
    state: Mutex<ArmState>,
}

impl ChooserArms {
    pub fn new() -> Self {
        Self::default()
    }

    fn with<T>(&self, update: impl FnOnce(&mut ArmState) -> T) -> T {
        update(&mut self.state.lock().unwrap_or_else(PoisonError::into_inner))
    }

    pub fn arm(&self, tab: &str, paths: Vec<PathBuf>, now: Instant) {
        self.with(|state| {
            state.answered.remove(tab);
            state.arms.insert(tab.to_string(), (paths, now));
        });
    }

    pub fn is_armed(&self, tab: &str, now: Instant) -> bool {
        self.with(|state| {
            state
                .arms
                .get(tab)
                .is_some_and(|(_, at)| now.saturating_duration_since(*at) < CHOOSER_TTL)
        })
    }

    /// Takes the arm, so one upload answers one chooser.
    pub fn take(&self, tab: &str, now: Instant) -> Option<Vec<PathBuf>> {
        self.with(|state| {
            let (paths, at) = state.arms.remove(tab)?;
            (now.saturating_duration_since(at) < CHOOSER_TTL).then_some(paths)
        })
    }

    pub fn note_answered(&self, tab: &str, count: usize) {
        self.with(|state| state.answered.insert(tab.to_string(), count));
    }

    pub fn take_answered(&self, tab: &str) -> Option<usize> {
        self.with(|state| state.answered.remove(tab))
    }

    pub fn clear(&self, tab: &str) {
        self.with(|state| {
            state.arms.remove(tab);
            state.answered.remove(tab);
        });
    }

    pub fn clear_all(&self) {
        self.with(|state| {
            state.arms.clear();
            state.answered.clear();
        });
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

pub type SessionEpoch = (u64, u64);

pub struct StagedInput<'a> {
    pub original: &'a Path,
    pub bytes: &'a [u8],
}

/// Where the bytes that were read once are put for the page to pick up. The engine's chooser
/// takes a path, so the real store writes a private copy and the path handed over is that copy,
/// never the file the agent could have swapped.
pub trait UploadStore: Send + Sync {
    fn epoch(&self, _session: &str) -> SessionEpoch {
        (0, 0)
    }

    fn stage_at(
        &self,
        session: &str,
        epoch: SessionEpoch,
        files: &[StagedInput<'_>],
    ) -> io::Result<Vec<PathBuf>>;

    fn stage(&self, session: &str, files: &[StagedInput<'_>]) -> io::Result<Vec<PathBuf>> {
        self.stage_at(session, self.epoch(session), files)
    }
    fn clear_session(&self, session: &str);
    fn clear_all(&self);
    fn root(&self) -> Option<PathBuf>;
}

pub struct PassThrough;

impl UploadStore for PassThrough {
    fn stage_at(
        &self,
        _session: &str,
        _epoch: SessionEpoch,
        files: &[StagedInput<'_>],
    ) -> io::Result<Vec<PathBuf>> {
        Ok(files
            .iter()
            .map(|file| file.original.to_path_buf())
            .collect())
    }

    fn clear_session(&self, _session: &str) {}

    fn clear_all(&self) {}

    fn root(&self) -> Option<PathBuf> {
        None
    }
}

pub const SESSION_COPY_BUDGET: u64 = 1024 * 1024 * 1024;

#[derive(Default)]
struct CopyLedger {
    used: HashMap<String, u64>,
    epochs: HashMap<String, u64>,
    all: u64,
}

impl CopyLedger {
    fn epoch(&self, session: &str) -> SessionEpoch {
        (self.all, self.epochs.get(session).copied().unwrap_or(0))
    }
}

pub struct PrivateCopies {
    root: PathBuf,
    next: AtomicU64,
    budget: u64,
    ledger: Mutex<CopyLedger>,
}

impl PrivateCopies {
    pub fn new(root: PathBuf) -> Self {
        Self::with_budget(root, SESSION_COPY_BUDGET)
    }

    pub fn with_budget(root: PathBuf, budget: u64) -> Self {
        let resolved = create_private_dir(&root)
            .ok()
            .and_then(|()| dunce::canonicalize(&root).ok())
            .unwrap_or(root);
        Self {
            root: resolved,
            next: AtomicU64::new(0),
            budget,
            ledger: Mutex::new(CopyLedger::default()),
        }
    }

    fn session_dir(&self, session: &str) -> PathBuf {
        let safe: String = session
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        self.root.join(safe)
    }

    fn ledger<T>(&self, update: impl FnOnce(&mut CopyLedger) -> T) -> T {
        update(&mut self.ledger.lock().unwrap_or_else(PoisonError::into_inner))
    }

    fn write_batch(
        &self,
        session: &str,
        files: &[StagedInput<'_>],
    ) -> (PathBuf, io::Result<Vec<PathBuf>>) {
        let batch = self
            .session_dir(session)
            .join(self.next.fetch_add(1, Ordering::Relaxed).to_string());
        let written = (|| {
            create_private_dir(&batch)?;
            let mut copies = Vec::with_capacity(files.len());
            for (index, file) in files.iter().enumerate() {
                let name = file
                    .original
                    .file_name()
                    .ok_or_else(|| io::Error::from(io::ErrorKind::InvalidInput))?;
                let dir = batch.join(index.to_string());
                create_private_dir(&dir)?;
                let copy = dir.join(name);
                write_private_file(&copy, file.bytes)?;
                copies.push(copy);
            }
            Ok(copies)
        })();
        (batch, written)
    }

    /// `after` runs between the write and the check that the session was not cleared meanwhile; it
    /// exists so a test can clear at exactly that point.
    pub(crate) fn stage_then(
        &self,
        session: &str,
        epoch: SessionEpoch,
        files: &[StagedInput<'_>],
        after: impl FnOnce(&[PathBuf]),
    ) -> io::Result<Vec<PathBuf>> {
        let need: u64 = files.iter().map(|file| file.bytes.len() as u64).sum();
        self.ledger(|ledger| {
            if ledger.epoch(session) != epoch {
                return Err(io::Error::from(io::ErrorKind::Interrupted));
            }
            let used = ledger.used.entry(session.to_string()).or_default();
            if used.saturating_add(need) > self.budget {
                return Err(io::Error::from(io::ErrorKind::QuotaExceeded));
            }
            *used += need;
            Ok(())
        })?;
        let (batch, written) = self.write_batch(session, files);
        if let Ok(copies) = &written {
            after(copies);
        }
        let cleared = self.ledger(|ledger| {
            let cleared = ledger.epoch(session) != epoch;
            if !cleared
                && written.is_err()
                && let Some(used) = ledger.used.get_mut(session)
            {
                *used = used.saturating_sub(need);
            }
            cleared
        });
        if cleared || written.is_err() {
            let _ = std::fs::remove_dir_all(&batch);
        }
        if cleared {
            return Err(io::Error::from(io::ErrorKind::Interrupted));
        }
        written
    }
}

impl UploadStore for PrivateCopies {
    fn epoch(&self, session: &str) -> SessionEpoch {
        self.ledger(|ledger| ledger.epoch(session))
    }

    fn stage_at(
        &self,
        session: &str,
        epoch: SessionEpoch,
        files: &[StagedInput<'_>],
    ) -> io::Result<Vec<PathBuf>> {
        self.stage_then(session, epoch, files, |_| {})
    }

    fn clear_session(&self, session: &str) {
        self.ledger(|ledger| {
            ledger.used.remove(session);
            *ledger.epochs.entry(session.to_string()).or_default() += 1;
        });
        let _ = std::fs::remove_dir_all(self.session_dir(session));
    }

    fn clear_all(&self) {
        self.ledger(|ledger| {
            ledger.used.clear();
            ledger.all += 1;
        });
        let Ok(entries) = std::fs::read_dir(&self.root) else {
            return;
        };
        for entry in entries.flatten() {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }

    fn root(&self) -> Option<PathBuf> {
        Some(self.root.clone())
    }
}

#[cfg(unix)]
fn create_private_dir(path: &Path) -> io::Result<()> {
    use std::os::unix::fs::DirBuilderExt;

    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(path)
}

#[cfg(not(unix))]
fn create_private_dir(path: &Path) -> io::Result<()> {
    std::fs::create_dir_all(path)
}

#[cfg(unix)]
fn write_private_file(path: &Path, bytes: &[u8]) -> io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;

    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)?
        .write_all(bytes)
}

#[cfg(not(unix))]
fn write_private_file(path: &Path, bytes: &[u8]) -> io::Result<()> {
    std::fs::write(path, bytes)
}

pub fn with_upload_root(mut roots: Vec<PathBuf>, store: &dyn UploadStore) -> Vec<PathBuf> {
    roots.extend(store.root());
    roots
}
