use std::path::{Path, PathBuf};

use tauri::State;

use super::shared::{resolve_openspec_dir, resolve_session_cwd};
use crate::db::SharedDb;

/// Validate that a configured path resolves to something usable.
/// `kind` accepts: `dir` (must exist + be directory), `file` (must exist),
/// `executable` (PATH lookup OR absolute path that's executable).
#[derive(Clone, serde::Serialize)]
pub struct PathValidation {
    pub exists: bool,
    pub is_dir: bool,
    pub is_file: bool,
    pub is_executable: bool,
    pub resolved_path: Option<String>,
    pub error: Option<String>,
}

#[tauri::command]
pub fn validate_path(path: String, kind: String, case_insensitive: Option<bool>) -> PathValidation {
    fn expand_home(input: &str) -> PathBuf {
        if let Some(rest) = input.strip_prefix("~/")
            && let Some(home) = dirs::home_dir()
        {
            return home.join(rest);
        }
        PathBuf::from(input)
    }

    if path.trim().is_empty() {
        return PathValidation {
            exists: false,
            is_dir: false,
            is_file: false,
            is_executable: false,
            resolved_path: None,
            error: Some("path is empty".into()),
        };
    }

    if kind == "executable" && !path.contains('/') {
        // `which` crate, not `Command::new("which")`: cross-platform (no
        // dependency on a `which`/`where.exe` binary in PATH) and a single
        // lookup instead of two shell-outs.
        match which::which(&path) {
            Ok(resolved) => {
                return PathValidation {
                    exists: true,
                    is_dir: false,
                    is_file: true,
                    is_executable: true,
                    resolved_path: Some(resolved.to_string_lossy().into_owned()),
                    error: None,
                };
            }
            Err(_) => {
                return PathValidation {
                    exists: false,
                    is_dir: false,
                    is_file: false,
                    is_executable: false,
                    resolved_path: None,
                    error: Some(format!("'{path}' not found in PATH")),
                };
            }
        }
    }

    let mut resolved = expand_home(&path);
    // Mirrors the save-time normalization of Obsidian path fields, so live
    // validation doesn't reject a path that Apply would accept.
    if case_insensitive == Some(true) && std::fs::metadata(&resolved).is_err() {
        resolved = PathBuf::from(crate::obsidian::config::resolve_case_insensitive(
            &resolved.to_string_lossy(),
        ));
    }
    let metadata = std::fs::metadata(&resolved);
    match metadata {
        Ok(meta) => {
            let is_dir = meta.is_dir();
            let is_file = meta.is_file();
            let is_executable = {
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    meta.permissions().mode() & 0o111 != 0
                }
                #[cfg(not(unix))]
                {
                    is_file
                }
            };
            PathValidation {
                exists: true,
                is_dir,
                is_file,
                is_executable,
                resolved_path: Some(resolved.display().to_string()),
                error: None,
            }
        }
        Err(e) => PathValidation {
            exists: false,
            is_dir: false,
            is_file: false,
            is_executable: false,
            resolved_path: Some(resolved.display().to_string()),
            error: Some(e.to_string()),
        },
    }
}

// -- Editor commands --

/// (id, display_name, &[command_candidates])
/// First candidate found in PATH wins.
const KNOWN_EDITORS: &[(&str, &str, &[&str])] = &[
    ("zed", "Zed", &["zed"]),
    ("code", "VS Code", &["code"]),
    ("cursor", "Cursor", &["cursor"]),
    ("windsurf", "Windsurf", &["windsurf"]),
    ("antigravity", "Antigravity", &["antigravity"]),
    ("webstorm", "WebStorm", &["webstorm"]),
    ("phpstorm", "PhpStorm", &["phpstorm"]),
    (
        "pycharm",
        "PyCharm",
        &["pycharm", "pycharm-professional", "pycharm-community"],
    ),
    (
        "idea",
        "IntelliJ IDEA",
        &["idea", "intellij-idea-ultimate", "intellij-idea-community"],
    ),
    ("clion", "CLion", &["clion"]),
    ("goland", "GoLand", &["goland"]),
    ("rustrover", "RustRover", &["rustrover", "rust-rover"]),
    ("rider", "Rider", &["rider"]),
    ("subl", "Sublime Text", &["subl"]),
    ("nvim", "Neovim", &["nvim"]),
    ("vim", "Vim", &["vim"]),
];

/// Info about an editor detected on the system.
#[derive(Clone, serde::Serialize)]
pub struct EditorInfo {
    pub id: String,
    pub name: String,
    pub command: String,
    pub available: bool,
}

/// Find the first available command candidate via the `which` crate.
pub(crate) fn find_available_command(candidates: &[&str]) -> Option<String> {
    candidates
        .iter()
        .find(|cmd| which::which(cmd).is_ok())
        .map(|cmd| cmd.to_string())
}

/// Detect which editors are available on the system via `which`.
#[tauri::command]
pub fn detect_editors() -> Vec<EditorInfo> {
    KNOWN_EDITORS
        .iter()
        .map(|(id, name, candidates)| {
            let resolved = find_available_command(candidates);
            EditorInfo {
                id: id.to_string(),
                name: name.to_string(),
                command: resolved.clone().unwrap_or_default(),
                available: resolved.is_some(),
            }
        })
        .collect()
}

/// Open a session's working directory (or a specific file) in an editor.
///
/// If `file_path` is given (absolute), opens that file.
/// If `spec_change_name` + `spec_artifact_path` are given, resolves via openspec dir.
/// Otherwise opens just the project directory.
#[tauri::command]
pub fn open_in_editor(
    db: State<'_, SharedDb>,
    session_id: String,
    editor_id: String,
    file_path: Option<String>,
    spec_change_name: Option<String>,
    spec_artifact_path: Option<String>,
) -> Result<(), String> {
    let (cwd, resolved_file) = {
        let db = db.lock().map_err(|e| e.to_string())?;
        let cwd = resolve_session_cwd(&db, &session_id)?;

        let resolved_file = if let Some(fp) = file_path {
            Some(PathBuf::from(fp))
        } else if let (Some(change), Some(artifact)) = (&spec_change_name, &spec_artifact_path) {
            // Resolve openspec artifact to absolute path
            let changes_dir = resolve_openspec_dir(&db, &session_id)?.join("changes");
            let change_dir = changes_dir.join(change);
            let path = if change_dir.exists() {
                change_dir.join(artifact)
            } else {
                changes_dir.join("archive").join(change).join(artifact)
            };
            path.exists().then_some(path)
        } else {
            None
        };
        (cwd, resolved_file)
    };

    open_in_editor_core(
        &cwd,
        &editor_id,
        resolved_file.as_deref(),
        &|command| find_available_command(&[command]),
        &spawn_editor,
    )
}

pub(crate) type EditorSpawn<'a> =
    dyn Fn(&str, &std::path::Path, Option<&std::path::Path>) -> Result<(), String> + 'a;

pub(crate) fn spawn_editor(
    command: &str,
    cwd: &std::path::Path,
    file: Option<&std::path::Path>,
) -> Result<(), String> {
    let mut process = std::process::Command::new(command);
    // Spawn cwd matches the session — relative file paths from list_directory
    // would otherwise resolve against nergal's launch dir and the editor
    // would report "failed to load".
    process.current_dir(cwd);
    process.arg(cwd);
    if let Some(file) = file {
        process.arg(file);
    }
    crate::platform_spawn::SpawnReaped::spawn_reaped(&mut process)
        .map_err(|e| format!("failed to open {command}: {e}"))?;
    Ok(())
}

pub(crate) fn open_in_editor_core(
    cwd: &std::path::Path,
    editor_id: &str,
    file: Option<&std::path::Path>,
    which: &dyn Fn(&str) -> Option<String>,
    spawn: &EditorSpawn<'_>,
) -> Result<(), String> {
    let candidates = KNOWN_EDITORS
        .iter()
        .find(|(id, _, _)| *id == editor_id)
        .map(|(_, _, c)| *c)
        .ok_or_else(|| format!("unknown editor: {editor_id}"))?;

    let cmd = candidates
        .iter()
        .find_map(|candidate| which(candidate))
        .ok_or_else(|| format!("editor {editor_id} not found in PATH"))?;

    tracing::info!(
        "open_in_editor: cmd={cmd} cwd={} file={file:?}",
        cwd.display()
    );
    spawn(&cmd, cwd, file)
}

// ── File Browser ──

#[derive(serde::Serialize)]
pub struct DirEntry {
    pub(crate) name: String,
    pub(crate) is_dir: bool,
    pub(crate) path: String,
}

/// Resolves the working root under a short lock, so callers can walk the tree or read files
/// without holding the database.
pub(crate) fn resolve_session_root(db: &SharedDb, session_id: &str) -> Result<PathBuf, String> {
    let db = db.lock().map_err(|e| e.to_string())?;
    resolve_session_cwd(&db, session_id)
}

#[tauri::command]
pub fn list_directory(
    session_id: String,
    path: String,
    db: State<'_, SharedDb>,
) -> Result<Vec<DirEntry>, String> {
    let cwd = resolve_session_root(db.inner(), &session_id)?;
    list_directory_core(&cwd, &path)
}

pub(crate) fn list_directory_core(
    root: &std::path::Path,
    path: &str,
) -> Result<Vec<DirEntry>, String> {
    let target = crate::fs_guard::resolve_within_base(root, path)?;

    let mut entries = Vec::new();
    let read_dir = std::fs::read_dir(&target).map_err(|e| e.to_string())?;

    for entry in read_dir {
        let entry = entry.map_err(|e| e.to_string())?;
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') {
            continue;
        }
        let metadata = entry.metadata().map_err(|e| e.to_string())?;
        let rel_path = if path == "." {
            name.clone()
        } else {
            format!("{}/{}", path, name)
        };
        entries.push(DirEntry {
            name,
            is_dir: metadata.is_dir(),
            path: rel_path,
        });
    }

    entries.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then(a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });

    Ok(entries)
}

const SEARCH_SKIP_DIRS: &[&str] = &[
    ".git",
    "node_modules",
    "target",
    "dist",
    "build",
    ".next",
    ".turbo",
    ".cache",
    "vendor",
    "__pycache__",
    ".venv",
    "venv",
    ".idea",
    ".vscode",
];
const SEARCH_MAX_RESULTS: usize = 500;

#[tauri::command]
pub fn search_files(
    session_id: String,
    query: String,
    db: State<'_, SharedDb>,
) -> Result<Vec<DirEntry>, String> {
    let cwd = resolve_session_root(db.inner(), &session_id)?;
    search_files_core(&cwd, &query)
}

pub(crate) fn search_files_core(
    cwd: &std::path::Path,
    query: &str,
) -> Result<Vec<DirEntry>, String> {
    let query_lc = query.trim().to_lowercase();
    if query_lc.is_empty() {
        return Ok(Vec::new());
    }
    let mut hits = Vec::new();
    let mut stack = vec![cwd.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let read = match std::fs::read_dir(&dir) {
            Ok(r) => r,
            Err(_) => continue,
        };
        for entry in read.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') && name != ".env" {
                continue;
            }
            let is_dir = entry.metadata().map(|m| m.is_dir()).unwrap_or(false);
            let entry_path = entry.path();
            if is_dir {
                if SEARCH_SKIP_DIRS.contains(&name.as_str()) {
                    continue;
                }
                stack.push(entry_path);
                continue;
            }
            if name.to_lowercase().contains(&query_lc) {
                let rel = entry_path
                    .strip_prefix(cwd)
                    .unwrap_or(&entry_path)
                    .to_string_lossy()
                    .into_owned();
                hits.push(DirEntry {
                    name,
                    is_dir: false,
                    path: rel,
                });
                if hits.len() >= SEARCH_MAX_RESULTS {
                    return Ok(hits);
                }
            }
        }
    }
    hits.sort_by_key(|a| a.path.to_lowercase());
    Ok(hits)
}

#[tauri::command]
pub fn read_file_content(
    session_id: String,
    path: String,
    db: State<'_, SharedDb>,
) -> Result<String, String> {
    let cwd = resolve_session_root(db.inner(), &session_id)?;
    let file_path = crate::fs_guard::resolve_within_base(&cwd, &path)?;
    std::fs::read_to_string(&file_path).map_err(|e| e.to_string())
}

#[derive(Debug, Clone, serde::Serialize)]
pub(crate) struct FileChunk {
    pub content: String,
    pub truncated: bool,
    pub next_offset: Option<u64>,
}

pub(crate) fn read_file_core(
    root: &std::path::Path,
    path: &str,
    offset: u64,
    limit: usize,
) -> Result<FileChunk, String> {
    use std::io::{Read, Seek, SeekFrom};

    let file_path = crate::fs_guard::resolve_within_base(root, path)?;
    let mut file = std::fs::File::open(&file_path).map_err(|e| e.to_string())?;
    let total = file.metadata().map_err(|e| e.to_string())?.len();
    if offset >= total {
        return Ok(FileChunk {
            content: String::new(),
            truncated: false,
            next_offset: None,
        });
    }
    file.seek(SeekFrom::Start(offset))
        .map_err(|e| e.to_string())?;
    // A UTF-8 character is at most 4 bytes, so 3 extra bytes always complete the last one.
    let mut raw = Vec::new();
    file.take(limit as u64 + 3)
        .read_to_end(&mut raw)
        .map_err(|e| e.to_string())?;
    let is_continuation = |byte: &u8| byte & 0xC0 == 0x80;
    let skip = if offset > 0 {
        raw.iter()
            .take(3)
            .take_while(|b| is_continuation(b))
            .count()
    } else {
        0
    };
    let body = &raw[skip..];
    let mut end = body.len().min(limit);
    while end < body.len() && is_continuation(&body[end]) {
        end += 1;
    }
    let content = std::str::from_utf8(&body[..end])
        .map_err(|_| "not_text: the file is not valid UTF-8 text".to_string())?
        .to_string();
    let consumed = offset + skip as u64 + end as u64;
    let more = consumed < total;
    Ok(FileChunk {
        content,
        truncated: more,
        next_offset: more.then_some(consumed),
    })
}

pub(crate) const WRITE_LIMIT_BYTES: usize = 2 * 1024 * 1024;

pub(crate) fn write_file_core(
    root: &std::path::Path,
    path: &str,
    content: &str,
) -> Result<String, String> {
    if content.len() > WRITE_LIMIT_BYTES {
        return Err(format!(
            "too_large: {} bytes is more than the {WRITE_LIMIT_BYTES} byte limit",
            content.len()
        ));
    }
    let file_path = crate::fs_guard::resolve_within_base_strict(root, path)?;
    if let Some(parent) = file_path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    crate::fs_guard::write_no_follow(&file_path, content.as_bytes()).map_err(|e| e.to_string())?;
    Ok(file_path.to_string_lossy().to_string())
}

#[tauri::command]
pub fn write_file_content(
    session_id: String,
    path: String,
    content: String,
    db: State<'_, SharedDb>,
) -> Result<String, String> {
    let cwd = resolve_session_root(db.inner(), &session_id)?;
    save_file_as_is(&cwd, &path, &content)
}

/// The editor save: no size limit and no directory creation, unlike the ctl write core.
pub(crate) fn save_file_as_is(
    root: &std::path::Path,
    path: &str,
    content: &str,
) -> Result<String, String> {
    let file_path = crate::fs_guard::resolve_within_base(root, path)?;
    std::fs::write(&file_path, content).map_err(|e| e.to_string())?;
    Ok(file_path.to_string_lossy().to_string())
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(tag = "status", rename_all = "lowercase")]
pub(crate) enum SaveOutcome {
    Written,
    Changed { disk: String },
    Missing,
}

#[tauri::command]
pub(crate) async fn save_file_if_unchanged(
    session_id: String,
    path: String,
    content: String,
    expected: Option<String>,
    target: Option<String>,
    db: State<'_, SharedDb>,
) -> Result<SaveOutcome, String> {
    let db = db.inner().clone();
    tokio::task::spawn_blocking(move || {
        let root = resolve_session_root(&db, &session_id)?;
        let loaded = target.as_deref().map(std::path::Path::new);
        save_if_unchanged(&root, &path, &content, expected.as_deref(), loaded)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub(crate) async fn file_save_target(
    session_id: String,
    path: String,
    db: State<'_, SharedDb>,
) -> Result<String, String> {
    let db = db.inner().clone();
    tokio::task::spawn_blocking(move || {
        let root = resolve_session_root(&db, &session_id)?;
        save_target(&root, &path)?
            .into_os_string()
            .into_string()
            .map_err(|_| "the path is not valid UTF-8".to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Writes `content` only over `expected` (`None`: only where no file is), by renaming a complete
/// temporary file over the target, so a failed write keeps the old content.
pub(crate) fn save_if_unchanged(
    root: &std::path::Path,
    path: &str,
    content: &str,
    expected: Option<&str>,
    loaded_target: Option<&std::path::Path>,
) -> Result<SaveOutcome, String> {
    let Some((base, target)) = resolve_save_target(root, path)? else {
        return match expected {
            Some(_) => Ok(SaveOutcome::Missing),
            None => Err("the folder of the file no longer exists".into()),
        };
    };
    refuse_change_to_protected(&base, std::path::Path::new(path), &target, loaded_target)?;
    // Before the temporary file, so a conflict is reported in a folder that takes no new file.
    let like = match check_disk(&target, expected)? {
        DiskCheck::Stop(outcome) => return Ok(outcome),
        DiskCheck::Proceed(meta) => meta,
    };
    let folder = target.parent().ok_or("the path has no parent folder")?;
    #[cfg(target_os = "linux")]
    let unnamed = save_unnamed(folder, &target, content, expected, like.as_ref())?;
    #[cfg(not(target_os = "linux"))]
    let unnamed: Option<SaveOutcome> = None;
    let outcome = match unnamed {
        Some(outcome) => outcome,
        None => save_named(folder, &target, content, expected, like.as_ref())?,
    };
    if outcome == SaveOutcome::Written {
        // The text is already in place; a failed folder sync is not a failed save.
        let _ = crate::atomic_write::sync_dir(folder);
    }
    Ok(outcome)
}

/// Writes the text to a file without a name and names it only to publish it, so that `git add -A`
/// never sees it and a killed app leaves nothing. `None` where the system cannot do that.
#[cfg(target_os = "linux")]
fn save_unnamed(
    folder: &std::path::Path,
    target: &std::path::Path,
    content: &str,
    expected: Option<&str>,
    like: Option<&std::fs::Metadata>,
) -> Result<Option<SaveOutcome>, String> {
    let Some(file) =
        crate::atomic_write::create_unnamed_synced(folder, content.as_bytes(), 0o666, like)
            .map_err(|e| e.to_string())?
    else {
        return Ok(None);
    };
    if let Some(outcome) = check_before_publish(target, expected)? {
        return Ok(Some(outcome));
    }
    // Without /proc the descriptor cannot be named: ENOENT.
    let unsupported = |e: &std::io::Error| {
        crate::atomic_write::is_link_unsupported(e) || e.kind() == std::io::ErrorKind::NotFound
    };
    if expected.is_none() {
        return match crate::atomic_write::link_unnamed(&file, target) {
            Ok(()) => Ok(Some(SaveOutcome::Written)),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => taken(target, &e).map(Some),
            Err(e) if unsupported(&e) => Ok(None),
            Err(e) => Err(e.to_string()),
        };
    }
    let temp = TempFile::name_in(folder);
    match crate::atomic_write::link_unnamed(&file, &temp.0) {
        Ok(()) => {}
        Err(e) if unsupported(&e) => return Ok(None),
        Err(e) => return Err(e.to_string()),
    }
    std::fs::rename(&temp.0, target).map_err(|e| e.to_string())?;
    Ok(Some(SaveOutcome::Written))
}

fn save_named(
    folder: &std::path::Path,
    target: &std::path::Path,
    content: &str,
    expected: Option<&str>,
    like: Option<&std::fs::Metadata>,
) -> Result<SaveOutcome, String> {
    let temp = TempFile::name_in(folder);
    crate::atomic_write::create_synced(&temp.0, content.as_bytes(), 0o666, like)
        .map_err(|e| e.to_string())?;
    if let Some(outcome) = check_before_publish(target, expected)? {
        return Ok(outcome);
    }
    if expected.is_some() {
        std::fs::rename(&temp.0, target).map_err(|e| e.to_string())?;
        return Ok(SaveOutcome::Written);
    }
    publish_new(&temp.0, target, content)
}

/// Compares again, now that only the publish is left: writing and syncing take long enough for
/// another writer to get in.
fn check_before_publish(
    target: &std::path::Path,
    expected: Option<&str>,
) -> Result<Option<SaveOutcome>, String> {
    if let DiskCheck::Stop(outcome) = check_disk(target, expected)? {
        return Ok(Some(outcome));
    }
    if expected.is_some() {
        // A rename ignores a read-only target; opening it for writing does not.
        std::fs::OpenOptions::new()
            .write(true)
            .open(target)
            .map_err(|e| e.to_string())?;
    }
    Ok(None)
}

pub(crate) fn save_target(
    root: &std::path::Path,
    path: &str,
) -> Result<std::path::PathBuf, String> {
    resolve_save_target(root, path)?
        .map(|(_, target)| target)
        .ok_or_else(|| "the folder of the file no longer exists".into())
}

/// The resolved root and the file a save writes: links are followed, also dangling ones, and the end
/// of the chain has to be inside the root. `None` when its folder does not exist.
pub(crate) fn resolve_save_target(
    root: &std::path::Path,
    path: &str,
) -> Result<Option<(std::path::PathBuf, std::path::PathBuf)>, String> {
    const LINK_LIMIT: usize = 40;

    let mut cursor = crate::fs_guard::resolve_within_base(root, path)?;
    let base = dunce::canonicalize(root)
        .map_err(|e| format!("failed to resolve session directory: {e}"))?;

    for _ in 0..LINK_LIMIT {
        let (Some(parent), Some(name)) = (cursor.parent(), cursor.file_name()) else {
            return Err("path escapes the session directory".into());
        };
        // The folder is resolved by the OS, because a link target may climb with `..`.
        let folder = match dunce::canonicalize(parent) {
            Ok(folder) => folder,
            Err(e) if is_gone(&e) => return Ok(None),
            Err(e) => return Err(e.to_string()),
        };
        let candidate = folder.join(name);
        match std::fs::read_link(&candidate) {
            Ok(link) => cursor = folder.join(link),
            Err(_) => {
                if !candidate.starts_with(&base) {
                    return Err("path escapes the session directory".into());
                }
                return Ok(Some((base, candidate)));
            }
        }
    }
    Err("too many symbolic links".into())
}

/// A link put in place after the tab read the file must not carry its text into git or into the
/// configuration of an agent. `loaded` is the file that read came from; without it, the requested
/// path taken as free of links.
fn refuse_change_to_protected(
    base: &std::path::Path,
    requested: &std::path::Path,
    target: &std::path::Path,
    loaded: Option<&std::path::Path>,
) -> Result<(), String> {
    use crate::ctl::confine::{is_agent_config, is_git_internal};

    // Only below the root: a worktree root may itself sit under `.claude`.
    let below = target.strip_prefix(base).unwrap_or(target);
    if !is_git_internal(below) && !is_agent_config(below) {
        return Ok(());
    }
    let unlinked = || {
        // As the caller spelled it below the root: resolving it would follow the links in question.
        let spelled = if requested.is_absolute() {
            requested
                .ancestors()
                .find(|a| dunce::canonicalize(a).is_ok_and(|folder| folder == base))
                .and_then(|root| requested.strip_prefix(root).ok())
                .unwrap_or(std::path::Path::new(""))
        } else {
            requested
        };
        base.join(spelled)
    };
    if loaded != Some(target) && unlinked() != target {
        return Err("the file is now a link to a protected file".into());
    }
    Ok(())
}

pub(crate) fn is_gone(error: &std::io::Error) -> bool {
    matches!(
        error.kind(),
        std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
    )
}

enum DiskCheck {
    Proceed(Option<std::fs::Metadata>),
    Stop(SaveOutcome),
}

fn check_disk(target: &std::path::Path, expected: Option<&str>) -> Result<DiskCheck, String> {
    let disk = read_disk(target)?;
    Ok(match (disk, expected) {
        (None, None) => DiskCheck::Proceed(None),
        (None, Some(_)) => DiskCheck::Stop(SaveOutcome::Missing),
        (Some((text, meta)), Some(expected)) if text == expected => DiskCheck::Proceed(Some(meta)),
        (Some((disk, _)), _) => DiskCheck::Stop(SaveOutcome::Changed { disk }),
    })
}

fn read_disk(target: &std::path::Path) -> Result<Option<(String, std::fs::Metadata)>, String> {
    let meta = match std::fs::metadata(target) {
        Ok(meta) => meta,
        Err(e) if is_gone(&e) => return Ok(None),
        Err(e) => return Err(e.to_string()),
    };
    // Reading a FIFO would block for ever.
    if !meta.is_file() {
        return Err("not a regular file".into());
    }
    let bytes = match std::fs::read(target) {
        Ok(bytes) => bytes,
        Err(e) if is_gone(&e) => return Ok(None),
        Err(e) => return Err(e.to_string()),
    };
    let text = String::from_utf8(bytes).map_err(|_| "the file on disk is not valid UTF-8 text")?;
    Ok(Some((text, meta)))
}

/// Puts the temporary file under a name that must still be free.
fn publish_new(
    temp: &std::path::Path,
    target: &std::path::Path,
    content: &str,
) -> Result<SaveOutcome, String> {
    // A hard link never replaces, unlike a rename. Where the filesystem has no hard links, an
    // exclusive create keeps that guarantee.
    let published = std::fs::hard_link(temp, target).or_else(|e| {
        if !crate::atomic_write::is_link_unsupported(&e) {
            return Err(e);
        }
        crate::atomic_write::create_synced(target, content.as_bytes(), 0o666, None)
    });
    match published {
        Ok(()) => Ok(SaveOutcome::Written),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => taken(target, &e),
        Err(e) => Err(e.to_string()),
    }
}

fn taken(target: &std::path::Path, error: &std::io::Error) -> Result<SaveOutcome, String> {
    match read_disk(target)? {
        Some((disk, _)) => Ok(SaveOutcome::Changed { disk }),
        None => Err(error.to_string()),
    }
}

/// Removed on drop; after a rename the name is already gone.
struct TempFile(std::path::PathBuf);

impl TempFile {
    fn name_in(folder: &std::path::Path) -> Self {
        Self(folder.join(format!(
            ".nergal-save-{}.tmp",
            uuid::Uuid::new_v4().simple()
        )))
    }
}

impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// A subdirectory of the vault must stay relative and inside it: `Path::join` with an absolute
/// argument would replace the vault root.
pub(crate) fn validate_vault_subdir(subdir: &str) -> Result<(), String> {
    let sub = subdir.trim();
    if sub.starts_with('/') || sub.starts_with('~') || sub.starts_with('\\') {
        return Err(format!("vault subdirectory `{sub}` must be relative"));
    }
    if std::path::Path::new(sub).is_absolute() {
        return Err(format!("vault subdirectory `{sub}` must be relative"));
    }
    if sub.split(['/', '\\']).any(|c| c == "..") {
        return Err(format!("vault subdirectory `{sub}` must not contain `..`"));
    }
    Ok(())
}

/// Global search engine (obsidian-bridge M2). `active_workspace_id` resolves
/// the Vault/OpenSpec scopes; WorkspaceFiles carries its own id in the query.
#[tauri::command]
pub async fn search(
    db: State<'_, SharedDb>,
    query: crate::search::SearchQuery,
    active_workspace_id: Option<String>,
    // Narrows only the Vault scope, never the other scopes.
    vault_subdir: Option<String>,
) -> Result<Vec<crate::search::SearchHit>, String> {
    let ctx = build_search_context(
        db.inner(),
        active_workspace_id.as_deref(),
        vault_subdir.as_deref(),
        crate::config::Config::load().transcripts_directory,
        None,
    )?;

    tauri::async_runtime::spawn_blocking(move || {
        crate::search::SearchEngine::search(&query, &ctx).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

pub(crate) fn build_search_context(
    db: &SharedDb,
    active_workspace_id: Option<&str>,
    vault_subdir: Option<&str>,
    transcripts_dir: PathBuf,
    protected: Option<&[PathBuf]>,
) -> Result<crate::search::SearchContext, String> {
    let sub = vault_subdir.map(str::trim).filter(|s| !s.is_empty());
    if let Some(sub) = sub {
        validate_vault_subdir(sub)?;
    }
    let db = db.lock().map_err(|e| e.to_string())?;
    let active_workspace_id = match active_workspace_id {
        Some(id) if db.workspace_archived(id).map_err(|e| e.to_string())? => None,
        other => other,
    };

    let mut workspace_paths = std::collections::HashMap::new();
    let mut openspec_dir = None;
    for ws in db.get_workspaces().map_err(|e| e.to_string())? {
        if Some(ws.id.as_str()) == active_workspace_id {
            // Honor the per-workspace override (specs living outside the
            // repo); fall back to <repo>/openspec.
            let candidate = db
                .get_workspace_openspec_dir(&ws.id)
                .ok()
                .flatten()
                .map(|d| {
                    let expanded = crate::obsidian::config::expand_home(&d);
                    PathBuf::from(crate::obsidian::config::resolve_case_insensitive(&expanded))
                })
                .unwrap_or_else(|| ws.repo_path.join("openspec"));
            let inside_protected = protected.is_some_and(|roots| {
                let canonical = candidate
                    .canonicalize()
                    .unwrap_or_else(|_| candidate.clone());
                roots.iter().any(|root| canonical.starts_with(root))
            });
            if candidate.is_dir() && !inside_protected {
                openspec_dir = Some(candidate);
            }
        }
        workspace_paths.insert(ws.id, ws.repo_path);
    }

    let vault_root = active_workspace_id
        .and_then(|wid| crate::obsidian::config::resolve(wid, |w| db.get_obsidian_config(w)).ok())
        .and_then(|cfg| cfg.vault_root)
        .filter(|v| !v.is_empty())
        .map(|v| PathBuf::from(crate::obsidian::config::expand_home(&v)));

    let vault_root = match (sub, vault_root) {
        (Some(sub), Some(root)) => {
            // The saved subdir keeps whatever case the user typed;
            // on a case-sensitive FS a mismatch yields a non-existent
            // dir and the engine silently returns nothing. Case-correct
            // the join, and fall back to the whole vault if the scoped
            // dir still doesn't exist (mistyped subdir → search all,
            // not empty).
            let joined = root.join(sub);
            let resolved = PathBuf::from(crate::obsidian::config::resolve_case_insensitive(
                &joined.to_string_lossy(),
            ));
            if resolved.is_dir() {
                let canonical_root = root.canonicalize().unwrap_or_else(|_| root.clone());
                let canonical = resolved.canonicalize().map_err(|e| e.to_string())?;
                if !canonical.starts_with(&canonical_root) {
                    return Err(format!("vault subdirectory `{sub}` leaves the vault"));
                }
                Some(resolved)
            } else {
                Some(root)
            }
        }
        (Some(_), None) => None,
        (None, root) => root,
    };

    let mut denied_roots = protected.map(<[PathBuf]>::to_vec).unwrap_or_default();
    denied_roots.extend(archived_transcript_dirs(&db, &transcripts_dir)?);

    Ok(crate::search::SearchContext {
        vault_root,
        transcripts_dir: Some(transcripts_dir),
        openspec_dir,
        workspace_paths,
        denied_roots,
    })
}

fn archived_transcript_dirs(
    db: &crate::db::Database,
    transcripts_dir: &Path,
) -> Result<Vec<PathBuf>, String> {
    let root =
        dunce::canonicalize(transcripts_dir).unwrap_or_else(|_| transcripts_dir.to_path_buf());
    let archived = db.get_archived_workspaces().map_err(|e| e.to_string())?;
    if archived.is_empty() {
        return Ok(Vec::new());
    }
    let recorded = db
        .get_all_session_transcripts()
        .map_err(|e| e.to_string())?;
    // The transcript folder is named after the path the agent ran in, which for an old row can
    // be a symlink.
    let folders_of = |ws: &crate::models::Workspace| -> Vec<PathBuf> {
        ws.sessions
            .iter()
            .filter_map(|s| s.worktree_path.clone())
            .chain([ws.repo_path.clone()])
            .flat_map(|folder| {
                let canonical = dunce::canonicalize(&folder).ok();
                std::iter::once(folder).chain(canonical)
            })
            .map(|form| {
                root.join(crate::agents::claude_code::conversation::project_dir_name(
                    &form,
                ))
            })
            .collect()
    };
    let recorded_of = |ws: &crate::models::Workspace| -> Vec<PathBuf> {
        ws.sessions
            .iter()
            .filter_map(|s| recorded.get(&s.id))
            .map(|t| PathBuf::from(&t.transcript_path))
            .map(|path| dunce::canonicalize(&path).unwrap_or(path))
            .collect()
    };
    let visible = db.get_workspaces().map_err(|e| e.to_string())?;
    let shared: std::collections::HashSet<PathBuf> = visible
        .iter()
        .flat_map(|ws| {
            let used = recorded_of(ws).into_iter();
            let parents = used.filter_map(|p| p.parent().map(Path::to_path_buf));
            parents.chain(folders_of(ws)).collect::<Vec<_>>()
        })
        .collect();

    let mut denied = Vec::new();
    for ws in archived {
        denied.extend(folders_of(&ws));
        // A session whose worktree link was reset names its old folder only through its last
        // transcript; the folder also holds the earlier ones.
        for transcript in recorded_of(&ws) {
            match transcript.parent() {
                Some(folder) if folder.parent() == Some(&root) && !shared.contains(folder) => {
                    denied.push(folder.to_path_buf());
                }
                _ => {
                    denied.push(transcript.with_extension(""));
                    denied.push(transcript);
                }
            }
        }
    }
    Ok(denied)
}

#[cfg(test)]
#[path = "files_core_tests.rs"]
mod files_core_tests;

#[cfg(test)]
#[path = "files_review_tests.rs"]
mod files_review_tests;

#[cfg(test)]
#[path = "files_webview_tests.rs"]
mod files_webview_tests;

#[cfg(test)]
#[path = "files_autosave_tests.rs"]
mod files_autosave_tests;

#[cfg(all(test, unix))]
#[path = "files_autosave_links_tests.rs"]
mod files_autosave_links_tests;

#[cfg(test)]
#[path = "files_archive_tests.rs"]
mod files_archive_tests;
