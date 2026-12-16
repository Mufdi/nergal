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

/// Marks an open that failed because a symbolic link sits where the vetted path has none.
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

    fn open_at(dir: libc::c_int, name: &[u8], flags: libc::c_int) -> std::io::Result<OwnedFd> {
        let c_name = CString::new(name).map_err(|_| Error::from(ErrorKind::InvalidInput))?;
        // SAFETY: `c_name` is NUL-terminated and `dir` is `AT_FDCWD` or a descriptor the caller owns.
        let fd = unsafe { libc::openat(dir, c_name.as_ptr(), flags, 0o644 as libc::c_uint) };
        if fd < 0 {
            return Err(Error::last_os_error());
        }
        // SAFETY: `openat` returned a fresh descriptor that nothing else owns.
        Ok(unsafe { OwnedFd::from_raw_fd(fd) })
    }

    fn make_dir_at(dir: libc::c_int, name: &[u8]) -> std::io::Result<()> {
        let c_name = CString::new(name).map_err(|_| Error::from(ErrorKind::InvalidInput))?;
        // SAFETY: `c_name` is NUL-terminated and `dir` is a descriptor the caller owns.
        let made = unsafe { libc::mkdirat(dir, c_name.as_ptr(), 0o755) };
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

    /// Opens, and creates when missing, every folder of `path` from `/` without following a link,
    /// and returns the last folder with the final name still to open.
    pub(super) fn parent_of(path: &Path) -> std::io::Result<(OwnedFd, &std::ffi::OsStr)> {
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
        let mut dir = open_at(libc::AT_FDCWD, b"/", directory)?;
        for name in parents {
            let next = match open_at(dir.as_raw_fd(), name.as_bytes(), directory) {
                Ok(next) => next,
                Err(error) if error.raw_os_error() == Some(libc::ENOENT) => {
                    make_dir_at(dir.as_raw_fd(), name.as_bytes())?;
                    open_at(dir.as_raw_fd(), name.as_bytes(), directory).map_err(swapped)?
                }
                Err(error) => return Err(swapped(error)),
            };
            dir = next;
        }
        Ok((dir, last))
    }

    pub(super) fn open_final(
        dir: &OwnedFd,
        name: &std::ffi::OsStr,
        flags: libc::c_int,
    ) -> std::io::Result<std::fs::File> {
        open_at(dir.as_raw_fd(), name.as_bytes(), flags)
            .map(std::fs::File::from)
            .map_err(swapped)
    }
}

/// Opens `path` for appending, creating the file and any missing folder, and follows no
/// symbolic link in any component: each folder is opened from `/` with `O_NOFOLLOW`, so a
/// component swapped for a link after the path was vetted fails instead of redirecting the write.
#[cfg(unix)]
pub(crate) fn open_append_without_symlinks(path: &Path) -> std::io::Result<std::fs::File> {
    let (dir, last) = walk::parent_of(path)?;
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

/// Creates `path` and any missing folder without following a symbolic link in any component, and
/// fails with `AlreadyExists` when the name is taken, so nothing is truncated or redirected.
#[cfg(unix)]
pub(crate) fn create_new_without_symlinks(path: &Path, content: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let (dir, last) = walk::parent_of(path)?;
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
}
