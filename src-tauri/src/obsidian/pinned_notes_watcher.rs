//! Hot-reload watcher for pinned vault notes (N2). Watches the union of every
//! session's pinned-note files; on change it emits `vault:pinned-note-changed`
//! per affected session so the UI can offer an explicit re-inject (never auto).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use anyhow::{Context, Result};
use notify_debouncer_full::{Debouncer, RecommendedCache, new_debouncer};
use tauri::{AppHandle, Emitter};

#[derive(serde::Serialize, Clone)]
struct PinnedNoteChanged {
    session_id: String,
    path: String,
}

pub struct PinnedNotesWatcher {
    _debouncer: Debouncer<notify::RecommendedWatcher, RecommendedCache>,
    watched: PinMap,
}

/// Canonical note path to (session id, pinned path).
type PinMap = BTreeMap<PathBuf, Vec<(String, String)>>;

/// A rebuild is needed when this changes, not only the paths: a new session on a watched
/// note has to be reported too.
fn sessions_by_path(pins: &[(String, Vec<String>)]) -> PinMap {
    let mut map = PinMap::new();
    for (session_id, paths) in pins {
        for raw in paths {
            map.entry(canonical_or_raw(Path::new(raw)))
                .or_default()
                .push((session_id.clone(), raw.clone()));
        }
    }
    for sessions in map.values_mut() {
        sessions.sort();
    }
    map
}

/// Canonicalize best-effort; fall back to the raw path when the file can't be
/// resolved (e.g. a transient delete during an editor's save-replace).
fn canonical_or_raw(p: &Path) -> PathBuf {
    std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf())
}

impl PinnedNotesWatcher {
    /// `pins` = (session_id, [absolute note paths]). Watches each note's parent
    /// directory (deduped) so editor rename-replace saves are still caught.
    fn spawn(
        pins: &[(String, Vec<String>)],
        report: impl Fn(String, String) + Send + 'static,
    ) -> Result<Self> {
        // Keyed by canonical path so OS events (which may report the canonical
        // or temp-rename path) resolve; the value carries the ORIGINAL pinned
        // path so the emitted event — and the reinject that follows — read the
        // exact path that was pinned, not the raw event path.
        let path_to_sessions = sessions_by_path(pins);
        let watched = path_to_sessions.clone();
        let mut parents: Vec<PathBuf> = Vec::new();
        for (_, raw) in path_to_sessions.values().flatten() {
            if let Some(parent) = Path::new(raw).parent() {
                let parent = parent.to_path_buf();
                if !parents.contains(&parent) {
                    parents.push(parent);
                }
            }
        }

        let mut debouncer = new_debouncer(
            Duration::from_millis(200),
            None,
            move |result: notify_debouncer_full::DebounceEventResult| {
                let events = match result {
                    Ok(events) => events,
                    Err(errors) => {
                        for err in &errors {
                            tracing::warn!("pinned-notes watcher error: {err}");
                        }
                        return;
                    }
                };
                for ev in events {
                    // Reading a note (ripgrep/walkdir during a vault search)
                    // raises Access events on the watched dir — those must NOT
                    // be reported as "the note changed". Only real writes count.
                    if !matches!(
                        ev.kind,
                        notify::EventKind::Modify(_) | notify::EventKind::Create(_)
                    ) {
                        continue;
                    }
                    for path in &ev.paths {
                        let key = canonical_or_raw(path);
                        if let Some(sessions) = path_to_sessions.get(&key) {
                            for (session_id, pinned_path) in sessions {
                                report(session_id.clone(), pinned_path.clone());
                            }
                        }
                    }
                }
            },
        )
        .context("creating pinned-notes debouncer")?;

        for parent in &parents {
            if parent.is_dir() {
                debouncer
                    .watch(parent, notify::RecursiveMode::NonRecursive)
                    .with_context(|| format!("watching pinned-note dir: {}", parent.display()))?;
            }
        }

        Ok(Self {
            _debouncer: debouncer,
            watched,
        })
    }
}

type RefreshHook = Box<dyn Fn(&str) + Send + Sync>;

// The session cores get only the database, so they cannot reach the watcher state.
static REFRESH_HOOK: OnceLock<RefreshHook> = OnceLock::new();

/// Installs what runs, with the session id, each time a session with pins is stored.
pub fn install_refresh_hook(hook: impl Fn(&str) + Send + Sync + 'static) {
    // Only the first install counts.
    let _ = REFRESH_HOOK.set(Box::new(hook));
}

/// Callers must not hold the database lock: the hook takes it.
pub fn session_stored(session: &crate::models::Session) {
    if !session.pinned_note_paths.is_empty()
        && let Some(hook) = REFRESH_HOOK.get()
    {
        hook(&session.id);
    }
}

pub struct PinnedNotesWatcherState {
    inner: Mutex<Option<PinnedNotesWatcher>>,
    /// Without it a refresh that read older pins could install its watcher last. Taken
    /// before the database lock, never while holding it.
    refresh: Mutex<()>,
}

impl PinnedNotesWatcherState {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(None),
            refresh: Mutex::new(()),
        }
    }

    fn current_watched(&self) -> PinMap {
        self.inner
            .lock()
            .ok()
            .and_then(|g| g.as_ref().map(|w| w.watched.clone()))
            .unwrap_or_default()
    }

    /// Rebuild the watcher from the current pins. No-op when every path keeps the same
    /// sessions; tears the watcher down entirely when nothing is pinned.
    fn rebuild(&self, pins: &[(String, Vec<String>)], app: AppHandle) -> Result<()> {
        self.rebuild_with(pins, move |session_id, path| {
            let _ = app.emit(
                "vault:pinned-note-changed",
                PinnedNoteChanged { session_id, path },
            );
        })?;
        Ok(())
    }

    /// `read_pins` must release the database lock before it returns.
    pub fn refresh(
        &self,
        read_pins: impl FnOnce() -> Option<Vec<(String, Vec<String>)>>,
        app: AppHandle,
    ) -> Result<()> {
        let _held = self
            .refresh
            .lock()
            .map_err(|_| anyhow::anyhow!("pinned-notes refresh mutex poisoned"))?;
        match read_pins() {
            Some(pins) => self.rebuild(&pins, app),
            None => Ok(()),
        }
    }

    /// Returns whether the watcher was rebuilt; `report` receives (session id, pinned path).
    pub(crate) fn rebuild_with(
        &self,
        pins: &[(String, Vec<String>)],
        report: impl Fn(String, String) + Send + 'static,
    ) -> Result<bool> {
        let next = sessions_by_path(pins);

        if self.current_watched() == next {
            return Ok(false);
        }
        {
            let mut guard = self
                .inner
                .lock()
                .map_err(|_| anyhow::anyhow!("pinned-notes watcher mutex poisoned"))?;
            *guard = None;
        }
        if !next.is_empty() {
            let w = PinnedNotesWatcher::spawn(pins, report)?;
            *self
                .inner
                .lock()
                .map_err(|_| anyhow::anyhow!("pinned-notes watcher mutex poisoned"))? = Some(w);
        }
        Ok(true)
    }
}

impl Default for PinnedNotesWatcherState {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
#[path = "pinned_notes_watcher_tests.rs"]
mod watch_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_starts_empty() {
        let s = PinnedNotesWatcherState::new();
        assert!(s.current_watched().is_empty());
    }
}
