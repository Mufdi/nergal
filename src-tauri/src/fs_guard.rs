//! Path-containment guard for session-scoped filesystem commands
//! (harden-fs-command-path-traversal). The webview IPC boundary is not a
//! trust boundary, so every command that joins a caller-supplied path onto a
//! session base (cwd or openspec dir) must confine the result to that base.
//! Mirrors `obsidian::pinned_notes::is_within_vault`'s canonicalize +
//! `starts_with` discipline, generalized to return the vetted path so callers
//! never re-join the raw input themselves.

use std::path::{Component, Path, PathBuf};

/// Resolve `rel` against `base`, confined to `base`'s canonical form.
///
/// - Any `..` (`Component::ParentDir`) in `rel` is rejected up front.
/// - An absolute `rel` is treated as the target directly (not joined onto
///   `base`) and accepted **only if** it canonicalizes inside `base`. This is
///   deliberate, not a hole: editor tabs opened from Activities or the
///   `open-file` deep link store absolute `filePath`s, so blanket-rejecting
///   absolute input would break that flow. The confinement check is
///   identical either way — both branches end in the same `starts_with`.
/// - A relative `rel` resolves as `base.join(rel)`.
/// - The target may not exist yet (a new file, or a nested dir a caller is
///   about to `create_dir_all`): the guard walks up to the nearest existing
///   ancestor, canonicalizes it, then lexically re-appends the remaining
///   (already `..`-free) components.
/// - Canonicalization resolves symlinks, so a symlink inside `base` pointing
///   outside is still caught by the final `starts_with` check (fail-closed).
///
/// Returns the vetted `PathBuf`. Callers must use it directly for the
/// filesystem operation rather than re-joining `rel` — using anything else
/// reopens the TOCTOU gap this guard closes.
pub(crate) fn resolve_within_base(base: &Path, rel: &str) -> Result<PathBuf, String> {
    resolve(base, rel, false)
}

/// The agent-control (ctl) form of the guard: a dangling symlink anywhere in the path is
/// refused, because a write would follow it and create its target outside what was vetted. The
/// webview commands keep using `resolve_within_base`, which accepts it as it always did.
pub(crate) fn resolve_within_base_strict(base: &Path, rel: &str) -> Result<PathBuf, String> {
    resolve(base, rel, true)
}

fn resolve(base: &Path, rel: &str, refuse_dangling: bool) -> Result<PathBuf, String> {
    let rel_path = Path::new(rel);
    if rel_path
        .components()
        .any(|c| matches!(c, Component::ParentDir))
    {
        return Err("path escapes the session directory".into());
    }

    let target = if rel_path.is_absolute() {
        rel_path.to_path_buf()
    } else {
        base.join(rel_path)
    };

    let canonical_base = dunce::canonicalize(base)
        .map_err(|e| format!("failed to resolve session directory: {e}"))?;

    let canonical_target = canonicalize_with_missing_tail(&target, refuse_dangling)
        .map_err(|_| "path escapes the session directory".to_string())?;

    if !canonical_target.starts_with(&canonical_base) {
        return Err("path escapes the session directory".into());
    }

    Ok(canonical_target)
}

/// Canonicalize `target`, walking up to the nearest existing ancestor when
/// the leaf (or several trailing components) do not exist yet, then
/// lexically re-appends the missing tail onto the canonicalized ancestor.
/// The tail is guaranteed `..`-free by the caller's up-front check, so the
/// lexical append cannot escape the ancestor a second time.
fn canonicalize_with_missing_tail(
    target: &Path,
    refuse_dangling: bool,
) -> std::io::Result<PathBuf> {
    let mut missing_tail = Vec::new();
    let mut cursor = target;

    loop {
        match dunce::canonicalize(cursor) {
            Ok(canonical_ancestor) => {
                let mut result = canonical_ancestor;
                for component in missing_tail.iter().rev() {
                    result.push(component);
                }
                return Ok(result);
            }
            Err(e) => {
                if refuse_dangling
                    && std::fs::symlink_metadata(cursor).is_ok_and(|m| m.file_type().is_symlink())
                {
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::InvalidInput,
                        "dangling symlink in the path",
                    ));
                }
                let (Some(parent), Some(file_name)) = (cursor.parent(), cursor.file_name()) else {
                    return Err(e);
                };
                missing_tail.push(file_name.to_os_string());
                cursor = parent;
            }
        }
    }
}

pub(crate) fn write_file(path: &Path, content: &[u8], no_follow: bool) -> std::io::Result<()> {
    if no_follow {
        write_no_follow(path, content)
    } else {
        std::fs::write(path, content)
    }
}

/// Writes without following a symlink at the final component: the vetted path was
/// canonicalized earlier, so a symlink here means the tree changed since the check.
#[cfg(unix)]
pub(crate) fn write_no_follow(path: &Path, content: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .custom_flags(libc::O_NOFOLLOW)
        .open(path)?;
    file.write_all(content)
}

#[cfg(not(unix))]
pub(crate) fn write_no_follow(path: &Path, content: &[u8]) -> std::io::Result<()> {
    if std::fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_symlink()) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "refusing to write through a symlink",
        ));
    }
    std::fs::write(path, content)
}

#[cfg(not(unix))]
fn create_new_no_follow(path: &Path, content: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)?
        .write_all(content)
}

#[derive(Debug)]
pub(crate) struct SymlinkRefused;

impl std::fmt::Display for SymlinkRefused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("a symbolic link was found in a path that was checked to have none")
    }
}

impl std::error::Error for SymlinkRefused {}

pub(crate) fn is_symlink_refusal(error: &std::io::Error) -> bool {
    error
        .get_ref()
        .is_some_and(|inner| inner.is::<SymlinkRefused>())
}

#[cfg(unix)]
mod walk {
    use std::ffi::CString;
    use std::io::{Error, ErrorKind};
    use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
    use std::os::unix::ffi::OsStrExt;
    use std::path::Path;

    use super::SymlinkRefused;

    /// `O_PATH` needs no read permission, so an ancestor that is only searchable (a 0711 home)
    /// still opens; other unix targets lack it and keep `O_RDONLY`.
    #[cfg(target_os = "linux")]
    const FOLDER_ACCESS: libc::c_int = libc::O_PATH;
    #[cfg(not(target_os = "linux"))]
    const FOLDER_ACCESS: libc::c_int = libc::O_RDONLY;

    fn open_at(
        dir: libc::c_int,
        name: &[u8],
        flags: libc::c_int,
        mode: libc::c_uint,
    ) -> std::io::Result<OwnedFd> {
        let c_name = CString::new(name).map_err(|_| Error::from(ErrorKind::InvalidInput))?;
        // SAFETY: `c_name` is NUL-terminated and `dir` is `AT_FDCWD` or a descriptor the caller owns.
        let fd = unsafe { libc::openat(dir, c_name.as_ptr(), flags, mode) };
        if fd < 0 {
            return Err(Error::last_os_error());
        }
        // SAFETY: `openat` returned a fresh descriptor that nothing else owns.
        Ok(unsafe { OwnedFd::from_raw_fd(fd) })
    }

    fn make_dir_at(dir: libc::c_int, name: &[u8], mode: libc::mode_t) -> std::io::Result<()> {
        let c_name = CString::new(name).map_err(|_| Error::from(ErrorKind::InvalidInput))?;
        // SAFETY: `c_name` is NUL-terminated and `dir` is a descriptor the caller owns.
        let made = unsafe { libc::mkdirat(dir, c_name.as_ptr(), mode) };
        if made != 0 && Error::last_os_error().raw_os_error() != Some(libc::EEXIST) {
            return Err(Error::last_os_error());
        }
        Ok(())
    }

    fn swapped(error: Error) -> Error {
        match error.raw_os_error() {
            Some(libc::ELOOP | libc::ENOTDIR) => {
                Error::new(ErrorKind::InvalidInput, SymlinkRefused)
            }
            _ => error,
        }
    }

    pub(super) fn parent_of(
        path: &Path,
        create_missing: bool,
    ) -> std::io::Result<(OwnedFd, &std::ffi::OsStr)> {
        if !path.is_absolute() {
            return Err(Error::from(ErrorKind::InvalidInput));
        }
        let mut names = Vec::new();
        for component in path.components() {
            match component {
                std::path::Component::RootDir => {}
                std::path::Component::Normal(name) => names.push(name),
                _ => return Err(Error::from(ErrorKind::InvalidInput)),
            }
        }
        let (last, parents) = names
            .split_last()
            .ok_or_else(|| Error::from(ErrorKind::InvalidInput))?;
        let directory = FOLDER_ACCESS | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC;
        let mut dir = open_at(libc::AT_FDCWD, b"/", directory, 0o644)?;
        for name in parents {
            let next = match open_at(dir.as_raw_fd(), name.as_bytes(), directory, 0o644) {
                Ok(next) => next,
                Err(error) if create_missing && error.raw_os_error() == Some(libc::ENOENT) => {
                    make_dir_at(dir.as_raw_fd(), name.as_bytes(), 0o755)?;
                    open_at(dir.as_raw_fd(), name.as_bytes(), directory, 0o644).map_err(swapped)?
                }
                Err(error) => return Err(swapped(error)),
            };
            dir = next;
        }
        Ok((dir, last))
    }

    pub(super) fn rename_in(
        dir: &OwnedFd,
        from: &std::ffi::OsStr,
        to: &std::ffi::OsStr,
    ) -> std::io::Result<()> {
        let c_from =
            CString::new(from.as_bytes()).map_err(|_| Error::from(ErrorKind::InvalidInput))?;
        let c_to = CString::new(to.as_bytes()).map_err(|_| Error::from(ErrorKind::InvalidInput))?;
        // SAFETY: both names are NUL-terminated and `dir` is a descriptor the caller owns.
        let moved = unsafe {
            libc::renameat(
                dir.as_raw_fd(),
                c_from.as_ptr(),
                dir.as_raw_fd(),
                c_to.as_ptr(),
            )
        };
        if moved != 0 {
            return Err(Error::last_os_error());
        }
        Ok(())
    }

    pub(super) fn unlink_in(dir: &OwnedFd, name: &std::ffi::OsStr) {
        if let Ok(c_name) = CString::new(name.as_bytes()) {
            // SAFETY: `c_name` is NUL-terminated and `dir` is a descriptor the caller owns.
            unsafe { libc::unlinkat(dir.as_raw_fd(), c_name.as_ptr(), 0) };
        }
    }

    pub(super) fn open_final(
        dir: &OwnedFd,
        name: &std::ffi::OsStr,
        flags: libc::c_int,
    ) -> std::io::Result<std::fs::File> {
        open_at(dir.as_raw_fd(), name.as_bytes(), flags, 0o644)
            .map(std::fs::File::from)
            .map_err(swapped)
    }

    pub(super) fn create_final(
        dir: &OwnedFd,
        name: &std::ffi::OsStr,
        mode: libc::c_uint,
    ) -> std::io::Result<std::fs::File> {
        let flags = libc::O_WRONLY
            | libc::O_CREAT
            | libc::O_EXCL
            | libc::O_NOFOLLOW
            | libc::O_NOCTTY
            | libc::O_CLOEXEC;
        open_at(dir.as_raw_fd(), name.as_bytes(), flags, mode)
            .map(std::fs::File::from)
            .map_err(swapped)
    }

    pub(super) fn make_dir_in(
        dir: &OwnedFd,
        name: &std::ffi::OsStr,
        mode: libc::mode_t,
    ) -> std::io::Result<std::fs::File> {
        let c_name =
            CString::new(name.as_bytes()).map_err(|_| Error::from(ErrorKind::InvalidInput))?;
        // SAFETY: `c_name` is NUL-terminated and `dir` is a descriptor the caller owns.
        if unsafe { libc::mkdirat(dir.as_raw_fd(), c_name.as_ptr(), mode) } != 0 {
            // `EEXIST` included: someone else's folder must never get its mode changed here.
            return Err(Error::last_os_error());
        }
        let flags = libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC;
        match open_final(dir, name, flags) {
            Err(error) if error.kind() == ErrorKind::PermissionDenied => {
                // A process mask that takes the owner's read bit leaves nothing to open.
                // SAFETY: as for `mkdirat`; the flag keeps a link from being followed.
                let changed = unsafe {
                    libc::fchmodat(
                        dir.as_raw_fd(),
                        c_name.as_ptr(),
                        0o700,
                        libc::AT_SYMLINK_NOFOLLOW,
                    )
                };
                if changed != 0 {
                    return Err(Error::last_os_error());
                }
                open_final(dir, name, flags)
            }
            opened => opened,
        }
    }
}

/// Each folder is opened from `/` with `O_NOFOLLOW`, so a component swapped for a link after the
/// path was vetted fails instead of redirecting the write.
#[cfg(unix)]
pub(crate) fn open_append_without_symlinks(path: &Path) -> std::io::Result<std::fs::File> {
    let (dir, last) = walk::parent_of(path, true)?;
    let file = walk::open_final(
        &dir,
        last,
        libc::O_WRONLY
            | libc::O_APPEND
            | libc::O_CREAT
            | libc::O_NOFOLLOW
            | libc::O_NONBLOCK
            | libc::O_NOCTTY
            | libc::O_CLOEXEC,
    )?;
    if !file.metadata()?.file_type().is_file() {
        return Err(std::io::Error::from(std::io::ErrorKind::InvalidInput));
    }
    Ok(file)
}

/// The file is born `0600`: permissions are checked at open, so a wider birth mode would let
/// another user keep a descriptor to a secret. `AlreadyExists` when the name is taken.
#[cfg(unix)]
pub(crate) fn create_private_without_symlinks(path: &Path) -> std::io::Result<std::fs::File> {
    let (dir, last) = walk::parent_of(path, false)?;
    walk::create_final(&dir, last, 0o600)
}

#[cfg(not(unix))]
pub(crate) fn create_private_without_symlinks(path: &Path) -> std::io::Result<std::fs::File> {
    refuse_links(path)?;
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
}

#[cfg(not(unix))]
fn refuse_links(path: &Path) -> std::io::Result<()> {
    let linked = |p: &Path| std::fs::symlink_metadata(p).is_ok_and(|m| m.file_type().is_symlink());
    if linked(path) || path.parent().is_some_and(linked) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            SymlinkRefused,
        ));
    }
    Ok(())
}

/// Never follows a link or replaces a file, and leaves nothing behind when it fails.
pub(crate) fn copy_file_without_symlinks(
    source: &Path,
    target: &Path,
    max_bytes: u64,
    denied: u32,
) -> std::io::Result<u64> {
    let source = open_to_copy(source)?;
    let original = source.metadata()?;
    if !original.file_type().is_file() {
        return Err(std::io::Error::from(std::io::ErrorKind::InvalidInput));
    }
    let mut file = create_private_without_symlinks(target)?;
    let copied = fill_private(&source, &mut file, &original, max_bytes, denied);
    if copied.is_err() {
        remove_created(target);
    }
    copied
}

fn fill_private(
    source: &std::fs::File,
    target: &mut std::fs::File,
    original: &std::fs::Metadata,
    max_bytes: u64,
    denied: u32,
) -> std::io::Result<u64> {
    use std::io::Read;
    let copied = std::io::copy(&mut source.take(max_bytes.saturating_add(1)), target)?;
    if copied > max_bytes {
        return Err(std::io::Error::other("the file grew past the limit"));
    }
    set_original_mode(source, target, original, denied)?;
    Ok(copied)
}

#[cfg(unix)]
fn set_original_mode(
    source: &std::fs::File,
    file: &std::fs::File,
    original: &std::fs::Metadata,
    denied: u32,
) -> std::io::Result<()> {
    use std::os::fd::AsRawFd;
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    let mut mode = original.mode() & 0o777;
    // The copy may land in another group, or in a folder whose default access list adds users.
    // Neither may get more than everyone else had.
    if file.metadata()?.gid() != original.gid()
        || has_access_list(source.as_raw_fd())
        || has_access_list(file.as_raw_fd())
    {
        mode = group_as_others(mode);
    }
    file.set_permissions(std::fs::Permissions::from_mode(mode & !denied))
}

#[cfg(not(unix))]
fn set_original_mode(
    _source: &std::fs::File,
    _file: &std::fs::File,
    _original: &std::fs::Metadata,
    _denied: u32,
) -> std::io::Result<()> {
    Ok(())
}

/// The group keeps only the bits that all other users have too.
#[cfg(unix)]
fn group_as_others(mode: u32) -> u32 {
    mode & (!0o070 | ((mode & 0o007) << 3))
}

/// With an access list the group bits of the mode are its mask, not what the group may do.
#[cfg(target_os = "linux")]
fn has_access_list(file: std::os::fd::RawFd) -> bool {
    // SAFETY: the name is NUL-terminated and a size of zero writes nothing.
    let size = unsafe {
        libc::fgetxattr(
            file,
            c"system.posix_acl_access".as_ptr(),
            std::ptr::null_mut(),
            0,
        )
    };
    size >= 0
}

#[cfg(all(unix, not(target_os = "linux")))]
fn has_access_list(_file: std::os::fd::RawFd) -> bool {
    false
}

#[cfg(unix)]
struct FolderAccess {
    mode: u32,
    group: u32,
    listed: bool,
}

#[cfg(unix)]
impl FolderAccess {
    /// The mode, with group bits that never say more than what the group may do.
    fn strict_mode(&self) -> u32 {
        if self.listed {
            group_as_others(self.mode)
        } else {
            self.mode
        }
    }
}

#[cfg(unix)]
fn folder_access(path: &Path) -> std::io::Result<FolderAccess> {
    use std::os::fd::AsRawFd;
    use std::os::unix::fs::MetadataExt;
    let (dir, last) = walk::parent_of(path, false)?;
    let folder = walk::open_final(
        &dir,
        last,
        libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC,
    )?;
    let meta = folder.metadata()?;
    Ok(FolderAccess {
        mode: meta.mode() & 0o777,
        group: meta.gid(),
        listed: has_access_list(folder.as_raw_fd()),
    })
}

/// The bits a file below `copy` must not have: those of each class that may enter `copy` and
/// could not enter `original`.
#[cfg(unix)]
pub(crate) fn classes_let_in(original: &Path, copy: &Path) -> std::io::Result<u32> {
    let source = folder_access(original)?;
    let target = folder_access(copy)?;
    let source_mode = source.strict_mode();
    // Members of another group, and users that an access list of the copy names, were among the
    // other users of the original.
    let same_group = source.group == target.group && !target.listed;
    let group_entered = source_mode & 0o010 != 0 && (same_group || source_mode & 0o001 != 0);
    let mut denied = 0;
    // With an access list these bits are its mask: the most that the group or a named user has.
    if target.mode & 0o010 != 0 && !group_entered {
        denied |= 0o070;
    }
    if target.mode & 0o001 != 0 && source_mode & 0o001 == 0 {
        denied |= 0o007;
    }
    Ok(denied)
}

#[cfg(not(unix))]
pub(crate) fn classes_let_in(_original: &Path, _copy: &Path) -> std::io::Result<u32> {
    Ok(0)
}

#[cfg(unix)]
fn open_to_copy(path: &Path) -> std::io::Result<std::fs::File> {
    let (dir, last) = walk::parent_of(path, false)?;
    walk::open_final(
        &dir,
        last,
        libc::O_RDONLY | libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_NOCTTY | libc::O_CLOEXEC,
    )
}

#[cfg(not(unix))]
fn open_to_copy(path: &Path) -> std::io::Result<std::fs::File> {
    refuse_links(path)?;
    std::fs::File::open(path)
}

#[cfg(unix)]
fn remove_created(path: &Path) {
    if let Ok((dir, last)) = walk::parent_of(path, false) {
        walk::unlink_in(&dir, last);
    }
}

#[cfg(not(unix))]
fn remove_created(path: &Path) {
    if let Err(error) = std::fs::remove_file(path) {
        tracing::warn!(%error, "could not remove a partial copy");
    }
}

#[cfg(unix)]
pub(crate) fn make_folder_without_symlinks(path: &Path, original: &Path) -> std::io::Result<()> {
    use std::os::fd::AsRawFd;
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    let original = folder_access(original)?;
    let (dir, last) = walk::parent_of(path, false)?;
    let folder = walk::make_dir_in(&dir, last, (original.strict_mode() | 0o700) as libc::mode_t)?;
    let made = folder.metadata()?;
    // The setgid bit that a folder inherits from its parent stays.
    let mut bits = made.mode() & 0o7777 | 0o700;
    if made.gid() != original.group || has_access_list(folder.as_raw_fd()) {
        bits = group_as_others(bits);
    }
    folder.set_permissions(std::fs::Permissions::from_mode(bits))
}

#[cfg(not(unix))]
pub(crate) fn make_folder_without_symlinks(path: &Path, _original: &Path) -> std::io::Result<()> {
    refuse_links(path)?;
    std::fs::create_dir(path)
}

/// `AlreadyExists` when the name is taken, so nothing is truncated or redirected.
#[cfg(unix)]
pub(crate) fn create_new_without_symlinks(path: &Path, content: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let (dir, last) = walk::parent_of(path, true)?;
    let mut file = walk::open_final(
        &dir,
        last,
        libc::O_WRONLY
            | libc::O_CREAT
            | libc::O_EXCL
            | libc::O_NOFOLLOW
            | libc::O_NOCTTY
            | libc::O_CLOEXEC,
    )?;
    file.write_all(content)
}

/// Reads through the same no-follow walk as the writes, so a folder swapped for a link after the
/// path was vetted fails instead of reading a file outside the vault.
#[cfg(unix)]
pub(crate) fn read_without_symlinks(path: &Path) -> std::io::Result<Vec<u8>> {
    use std::io::Read;
    let (dir, last) = walk::parent_of(path, false)?;
    let mut file = walk::open_final(
        &dir,
        last,
        libc::O_RDONLY | libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_NOCTTY | libc::O_CLOEXEC,
    )?;
    if !file.metadata()?.file_type().is_file() {
        return Err(std::io::Error::from(std::io::ErrorKind::InvalidInput));
    }
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    Ok(bytes)
}

#[cfg(not(unix))]
pub(crate) fn read_without_symlinks(path: &Path) -> std::io::Result<Vec<u8>> {
    if std::fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_symlink()) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            SymlinkRefused,
        ));
    }
    std::fs::read(path)
}

pub(crate) fn read_to_string_without_symlinks(path: &Path) -> std::io::Result<String> {
    String::from_utf8(read_without_symlinks(path)?)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
}

/// The temporary sibling is opened through the no-follow walk, so a folder swapped for a link
/// after the path was vetted fails instead of redirecting the write.
#[cfg(unix)]
pub(crate) fn replace_without_symlinks(path: &Path, content: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::PermissionsExt;
    use std::sync::atomic::{AtomicU64, Ordering};
    static SEQ: AtomicU64 = AtomicU64::new(0);

    let (dir, last) = walk::parent_of(path, false)?;
    let existing = walk::open_final(
        &dir,
        last,
        libc::O_RDONLY | libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_NOCTTY | libc::O_CLOEXEC,
    )?;
    let meta = existing.metadata()?;
    if !meta.file_type().is_file() {
        return Err(std::io::Error::from(std::io::ErrorKind::InvalidInput));
    }
    let temp = std::ffi::OsString::from(format!(
        ".{}.{}.{}.tmp",
        last.to_string_lossy(),
        std::process::id(),
        SEQ.fetch_add(1, Ordering::Relaxed)
    ));
    let mut file = walk::open_final(
        &dir,
        &temp,
        libc::O_WRONLY
            | libc::O_CREAT
            | libc::O_EXCL
            | libc::O_NOFOLLOW
            | libc::O_NOCTTY
            | libc::O_CLOEXEC,
    )?;
    let swapped = file
        .write_all(content)
        .and_then(|()| {
            file.set_permissions(std::fs::Permissions::from_mode(
                meta.permissions().mode() & 0o7777,
            ))
        })
        .and_then(|()| walk::rename_in(&dir, &temp, last));
    if swapped.is_err() {
        walk::unlink_in(&dir, &temp);
    }
    swapped
}

#[cfg(not(unix))]
pub(crate) fn replace_without_symlinks(path: &Path, content: &[u8]) -> std::io::Result<()> {
    if std::fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_symlink()) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            SymlinkRefused,
        ));
    }
    crate::atomic_write::write_atomic(path, content).map_err(std::io::Error::other)
}

#[cfg(not(unix))]
pub(crate) fn create_new_without_symlinks(path: &Path, content: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    create_new_no_follow(path, content)
}

#[cfg(not(unix))]
pub(crate) fn open_append_without_symlinks(path: &Path) -> std::io::Result<std::fs::File> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    if std::fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_symlink()) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            SymlinkRefused,
        ));
    }
    std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mkdir(base: &Path, rel: &str) -> PathBuf {
        let dir = base.join(rel);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn touch(base: &Path, rel: &str) -> PathBuf {
        let path = base.join(rel);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(&path, "").unwrap();
        path
    }

    #[test]
    fn absolute_outside_base_rejected() {
        let base = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        let secret = touch(outside.path(), "secret.txt");
        let result = resolve_within_base(base.path(), secret.to_str().unwrap());
        assert!(result.is_err());
    }

    #[test]
    fn absolute_inside_base_accepted() {
        let base = tempfile::tempdir().unwrap();
        let file = touch(base.path(), "src/main.rs");
        let result = resolve_within_base(base.path(), file.to_str().unwrap()).unwrap();
        assert_eq!(result, dunce::canonicalize(&file).unwrap());
    }

    #[test]
    fn parent_dir_component_rejected() {
        let base = tempfile::tempdir().unwrap();
        touch(base.path(), "secret.txt");
        let result = resolve_within_base(base.path(), "../secret.txt");
        assert!(result.is_err());
    }

    #[test]
    #[cfg(unix)]
    fn symlink_escape_rejected() {
        let base = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        touch(outside.path(), "id_rsa");
        std::os::unix::fs::symlink(outside.path(), base.path().join("link")).unwrap();
        let result = resolve_within_base(base.path(), "link/id_rsa");
        assert!(result.is_err());
    }

    #[test]
    fn legitimate_nested_path_accepted() {
        let base = tempfile::tempdir().unwrap();
        let dir = mkdir(base.path(), "src/components");
        let result = resolve_within_base(base.path(), "src/components").unwrap();
        assert_eq!(result, dunce::canonicalize(&dir).unwrap());
    }

    #[test]
    fn new_file_in_base_accepted() {
        let base = tempfile::tempdir().unwrap();
        mkdir(base.path(), "notes");
        let result = resolve_within_base(base.path(), "notes/new.md").unwrap();
        assert_eq!(
            result,
            dunce::canonicalize(base.path())
                .unwrap()
                .join("notes/new.md")
        );
    }

    #[test]
    fn new_nested_dir_under_base_accepted() {
        let base = tempfile::tempdir().unwrap();
        mkdir(base.path(), "openspec/changes/x");
        let result =
            resolve_within_base(base.path(), "openspec/changes/x/specs/cap/spec.md").unwrap();
        assert_eq!(
            result,
            dunce::canonicalize(base.path())
                .unwrap()
                .join("openspec/changes/x/specs/cap/spec.md")
        );
    }

    #[test]
    fn change_name_traversal_rejected() {
        let base = tempfile::tempdir().unwrap();
        mkdir(base.path(), "changes/real-change");
        let result = resolve_within_base(base.path(), "../../..");
        assert!(result.is_err());
    }

    #[test]
    #[cfg(unix)]
    fn dangling_symlink_leaf_is_refused() {
        let base = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(".claude/settings.local.json", base.path().join("notes.md"))
            .unwrap();
        assert!(resolve_within_base_strict(base.path(), "notes.md").is_err());
    }

    #[test]
    #[cfg(unix)]
    fn dangling_symlink_in_the_middle_of_the_tail_is_refused() {
        let base = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink("nowhere", base.path().join("hole")).unwrap();
        assert!(resolve_within_base_strict(base.path(), "hole/deeper/a.txt").is_err());
    }

    #[test]
    #[cfg(unix)]
    fn write_no_follow_refuses_a_symlink_leaf() {
        let base = tempfile::tempdir().unwrap();
        let target = base.path().join("real.txt");
        std::fs::write(&target, "keep").unwrap();
        let link = base.path().join("link.txt");
        std::os::unix::fs::symlink(&target, &link).unwrap();
        assert!(write_no_follow(&link, b"x").is_err());
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "keep");
    }

    #[test]
    #[cfg(unix)]
    fn the_webview_guard_still_accepts_a_dangling_symlink_as_before() {
        let base = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink("later.md", base.path().join("notes.md")).unwrap();
        assert!(resolve_within_base(base.path(), "notes.md").is_ok());
        assert!(resolve_within_base(base.path(), "notes.md/../..").is_err());
    }

    #[test]
    #[cfg(unix)]
    fn write_file_without_the_flag_follows_a_symlink_like_std() {
        let base = tempfile::tempdir().unwrap();
        let link = base.path().join("link.txt");
        std::os::unix::fs::symlink("target.txt", &link).unwrap();
        write_file(&link, b"x", false).unwrap();
        assert_eq!(
            std::fs::read_to_string(base.path().join("target.txt")).unwrap(),
            "x"
        );
        assert!(write_file(&link, b"y", true).is_err());
    }

    #[test]
    fn write_no_follow_writes_a_regular_file() {
        let base = tempfile::tempdir().unwrap();
        let file = base.path().join("a.txt");
        write_no_follow(&file, b"old content").unwrap();
        write_no_follow(&file, b"new").unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "new");
    }

    #[cfg(unix)]
    #[test]
    fn append_walk_passes_an_ancestor_the_owner_cannot_read() {
        use std::os::unix::fs::PermissionsExt;
        if unsafe { libc::geteuid() } == 0 {
            return;
        }
        let base = tempfile::tempdir().unwrap();
        let ancestor = dunce::canonicalize(base.path()).unwrap().join("closed");
        std::fs::create_dir_all(ancestor.join("vault")).unwrap();
        let note = ancestor.join("vault").join("Inbox.md");
        // 0o311: x for traversal and w for the create, but no r, which is what a 0711 ancestor
        // owned by another user looks like to us.
        std::fs::set_permissions(&ancestor, std::fs::Permissions::from_mode(0o311)).unwrap();

        let opened = open_append_without_symlinks(&note);
        let created = create_new_without_symlinks(&ancestor.join("vault").join("n.md"), b"x");

        std::fs::set_permissions(&ancestor, std::fs::Permissions::from_mode(0o755)).unwrap();
        opened.unwrap();
        created.unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn create_new_walk_refuses_a_swapped_parent_and_an_existing_file() {
        let base = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        let root = dunce::canonicalize(base.path()).unwrap();
        std::os::unix::fs::symlink(outside.path(), root.join("swapped")).unwrap();

        let error = create_new_without_symlinks(&root.join("swapped/a/n.md"), b"x").unwrap_err();
        assert!(is_symlink_refusal(&error), "{error}");
        assert!(std::fs::read_dir(outside.path()).unwrap().next().is_none());

        create_new_without_symlinks(&root.join("fresh/a/n.md"), b"x").unwrap();
        let again = create_new_without_symlinks(&root.join("fresh/a/n.md"), b"y").unwrap_err();
        assert_eq!(again.kind(), std::io::ErrorKind::AlreadyExists);
        assert_eq!(
            std::fs::read_to_string(root.join("fresh/a/n.md")).unwrap(),
            "x"
        );
    }
    #[cfg(unix)]
    #[test]
    fn replace_walk_swaps_the_content_keeps_the_mode_and_leaves_no_temp() {
        use std::os::unix::fs::PermissionsExt;
        let base = tempfile::tempdir().unwrap();
        let root = dunce::canonicalize(base.path()).unwrap();
        let note = root.join("a").join("n.md");
        std::fs::create_dir_all(note.parent().unwrap()).unwrap();
        std::fs::write(&note, "old").unwrap();
        std::fs::set_permissions(&note, std::fs::Permissions::from_mode(0o640)).unwrap();

        replace_without_symlinks(&note, b"new").unwrap();

        assert_eq!(std::fs::read_to_string(&note).unwrap(), "new");
        let mode = std::fs::metadata(&note).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o640);
        let names: Vec<_> = std::fs::read_dir(note.parent().unwrap())
            .unwrap()
            .flatten()
            .map(|entry| entry.file_name())
            .collect();
        assert_eq!(names.len(), 1, "{names:?}");
    }

    #[cfg(unix)]
    #[test]
    fn replace_walk_refuses_a_swapped_parent_a_link_leaf_and_a_missing_file() {
        let base = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        let root = dunce::canonicalize(base.path()).unwrap();
        std::fs::write(outside.path().join("n.md"), "keep").unwrap();
        std::os::unix::fs::symlink(outside.path(), root.join("swapped")).unwrap();
        let leaf_target = root.join("real.md");
        std::fs::write(&leaf_target, "keep").unwrap();
        std::os::unix::fs::symlink(&leaf_target, root.join("link.md")).unwrap();

        let swapped =
            replace_without_symlinks(&root.join("swapped").join("n.md"), b"x").unwrap_err();
        let leaf = replace_without_symlinks(&root.join("link.md"), b"x").unwrap_err();
        let missing = replace_without_symlinks(&root.join("nope").join("n.md"), b"x").unwrap_err();

        assert!(is_symlink_refusal(&swapped), "{swapped}");
        assert!(is_symlink_refusal(&leaf), "{leaf}");
        assert_eq!(missing.kind(), std::io::ErrorKind::NotFound);
        assert!(
            !root.join("nope").exists(),
            "a replace never creates folders"
        );
        assert_eq!(
            std::fs::read_to_string(outside.path().join("n.md")).unwrap(),
            "keep"
        );
        assert_eq!(std::fs::read_to_string(&leaf_target).unwrap(), "keep");
    }
}
