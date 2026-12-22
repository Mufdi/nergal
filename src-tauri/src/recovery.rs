//! Copies of editor text that could not be saved to its file. They live in Nergal's data folder,
//! outside every repository, with an index that says which of them the user was told about.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use tauri::State;
use tauri_plugin_opener::OpenerExt;

use crate::db::SharedDb;

const INDEX: &str = "index.json";
const KEPT_AFTER_NOTICE_MS: i64 = 30 * 86_400_000;
/// Leaves room for the prefix within the 255 bytes that filesystems allow for a name.
const NAME_LIMIT_BYTES: usize = 120;

static LOCK: Mutex<()> = Mutex::new(());

#[derive(Debug, Clone, serde::Serialize)]
pub(crate) struct RecoveryNotice {
    pub path: String,
}

#[derive(serde::Serialize, serde::Deserialize)]
struct Entry {
    file: String,
    original: String,
    announced_at: Option<i64>,
}

#[tauri::command]
pub(crate) async fn write_recovery_copy(
    session_id: String,
    path: String,
    content: String,
    announced: bool,
    db: State<'_, SharedDb>,
) -> Result<(), String> {
    let db = db.inner().clone();
    tokio::task::spawn_blocking(move || {
        // A deleted session has no root any more: the path as the tab holds it still names the file.
        let original = crate::commands::resolve_session_root(&db, &session_id)
            .map(|root| root.join(&path).to_string_lossy().into_owned())
            .unwrap_or(path);
        write_copy(&folder()?, &original, &content, announced, now_ms()).map(drop)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub(crate) async fn take_recovery_notices() -> Result<Vec<RecoveryNotice>, String> {
    tokio::task::spawn_blocking(|| take_notices(&folder()?, now_ms()))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub(crate) async fn open_recovery_folder(app: tauri::AppHandle) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        let dir = folder()?;
        ensure_folder(&dir)?;
        app.opener()
            .open_path(dir.to_string_lossy().as_ref(), None::<&str>)
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

fn folder() -> Result<PathBuf, String> {
    dirs::data_dir()
        .map(|data| data.join("nergal").join("recovery"))
        .ok_or_else(|| "no data directory".to_string())
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| {
            i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX)
        })
}

/// The copy and its index entry are on disk when this returns, because the app exits right after.
pub(crate) fn write_copy(
    dir: &Path,
    original: &str,
    content: &str,
    announced: bool,
    now_ms: i64,
) -> Result<PathBuf, String> {
    let _guard = lock();
    ensure_folder(dir)?;
    let id = uuid::Uuid::new_v4().simple().to_string();
    let file = format!(
        "{now_ms}-{}-{}",
        id.get(..8).unwrap_or(&id),
        safe_name(original)
    );
    let path = dir.join(&file);
    crate::atomic_write::create_synced(&path, content.as_bytes(), 0o600, None)
        .map_err(|e| e.to_string())?;

    let indexed = read_index(dir).and_then(|mut entries| {
        entries.push(Entry {
            file,
            original: original.to_string(),
            announced_at: announced.then_some(now_ms),
        });
        write_index(dir, &entries)
    });
    if let Err(e) = indexed {
        // An unlisted copy would never be announced, and the caller is about to report a failure.
        let _ = std::fs::remove_file(&path);
        return Err(e);
    }
    Ok(path)
}

/// Returns the copies the user was never told about, marks them told, and deletes the ones told
/// more than 30 days ago.
pub(crate) fn take_notices(dir: &Path, now_ms: i64) -> Result<Vec<RecoveryNotice>, String> {
    let _guard = lock();
    let mut notices = Vec::new();
    let mut changed = false;
    let mut kept = Vec::new();

    for mut entry in read_index(dir)? {
        // The index is a file on disk: a name that leaves the folder is never touched.
        let plain = Path::new(&entry.file).file_name() == Some(entry.file.as_ref());
        let path = dir.join(&entry.file);
        let gone = std::fs::symlink_metadata(&path)
            .is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound);
        if !plain || entry.file == INDEX || gone {
            changed = true;
            continue;
        }
        match entry.announced_at {
            None => {
                notices.push(RecoveryNotice {
                    path: entry.original.clone(),
                });
                entry.announced_at = Some(now_ms);
                changed = true;
            }
            Some(at) if now_ms.saturating_sub(at) > KEPT_AFTER_NOTICE_MS => {
                if std::fs::remove_file(&path).is_ok() {
                    changed = true;
                    continue;
                }
            }
            Some(_) => {}
        }
        kept.push(entry);
    }

    // The notices are still worth showing when the mark cannot be stored; they come again.
    if changed && let Err(e) = write_index(dir, &kept) {
        tracing::warn!("recovery index not updated: {e}");
    }
    Ok(notices)
}

fn lock() -> MutexGuard<'static, ()> {
    LOCK.lock().unwrap_or_else(PoisonError::into_inner)
}

fn ensure_folder(dir: &Path) -> Result<(), String> {
    let create = || -> std::io::Result<()> {
        if let Some(parent) = dir.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut builder = std::fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        match builder.create(dir) {
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists && dir.is_dir() => Ok(()),
            made => made.and_then(|()| match dir.parent() {
                Some(parent) => crate::atomic_write::sync_dir(parent),
                None => Ok(()),
            }),
        }
    };
    create().map_err(|e| format!("recovery folder: {e}"))
}

/// The last component of `original`, reduced to characters that are a plain name everywhere. The
/// end survives a cut, so the extension stays.
fn safe_name(original: &str) -> String {
    let last = original
        .rsplit(['/', '\\'])
        .find(|part| !part.is_empty())
        .unwrap_or_default();
    let mut name: Vec<char> = Vec::new();
    let mut bytes = 0;
    for c in last.chars().rev() {
        let c = if c.is_alphanumeric() || matches!(c, '.' | '-' | '_') {
            c
        } else {
            '_'
        };
        bytes += c.len_utf8();
        if bytes > NAME_LIMIT_BYTES {
            break;
        }
        name.push(c);
    }
    name.iter().rev().collect()
}

/// A damaged index reads as empty: its copies stay on disk, and new ones are listed again.
fn read_index(dir: &Path) -> Result<Vec<Entry>, String> {
    match std::fs::read(dir.join(INDEX)) {
        Ok(bytes) => Ok(serde_json::from_slice(&bytes).unwrap_or_default()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(format!("recovery index: {e}")),
    }
}

fn write_index(dir: &Path, entries: &[Entry]) -> Result<(), String> {
    let bytes = serde_json::to_vec(entries).map_err(|e| e.to_string())?;
    let temp = dir.join(format!(".index-{}.tmp", uuid::Uuid::new_v4().simple()));
    let replace = || -> std::io::Result<()> {
        crate::atomic_write::create_synced(&temp, &bytes, 0o600, None)?;
        std::fs::rename(&temp, dir.join(INDEX))?;
        crate::atomic_write::sync_dir(dir)
    };
    let replaced = replace();
    if replaced.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    replaced.map_err(|e| format!("recovery index: {e}"))
}

#[cfg(test)]
#[path = "recovery_tests.rs"]
mod recovery_tests;
