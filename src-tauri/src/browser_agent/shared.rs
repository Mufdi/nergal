use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tokio::sync::Notify;

use super::access::{BrowserAgentAccess, Clock, Indicator};
use super::dialogs::{
    DialogAnswer, DialogDecision, DialogInfo, DialogKind, DialogSink, DialogSlot, NoSink,
    dialog_decision,
};
use super::tabs::{AgentTabs, Mirror};
use super::uploads::{ChooserArms, ChooserDecision, chooser_decision};
use crate::browser_webview::registry::{BrowserWebviewRegistry, LoadState};

pub const MAX_AGENT_TABS: usize = 8;

/// A native dialog has no close signal, so how long one still counts as possibly open is a window.
const NATIVE_DIALOG_WINDOW: Duration = Duration::from_secs(120);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PopupClaim {
    NotAgent,
    Accept,
    Swallow,
}

/// The one store of the agent's pins. The registry implements it, and eviction reads the same
/// flag, so nothing the agent targets can be closed to make room.
pub trait AgentPins: Send + Sync {
    fn set_pin(&self, tab: &str, pinned: bool);
    fn pinned_tabs(&self) -> Vec<String>;
}

/// Used where no registry is attached (the CLI daemon and the tests that do not need one).
#[derive(Default)]
struct LocalPins(Mutex<HashSet<String>>);

impl AgentPins for LocalPins {
    fn set_pin(&self, tab: &str, pinned: bool) {
        let mut tabs = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if pinned {
            tabs.insert(tab.to_string());
        } else {
            tabs.remove(tab);
        }
    }

    fn pinned_tabs(&self) -> Vec<String> {
        let tabs = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        tabs.iter().cloned().collect()
    }
}

impl AgentPins for BrowserWebviewRegistry {
    fn set_pin(&self, tab: &str, pinned: bool) {
        self.set_agent_pin(tab, pinned);
    }

    fn pinned_tabs(&self) -> Vec<String> {
        self.agent_pinned_tabs()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenedTab {
    pub tab_id: String,
    pub url: String,
}

#[derive(Default)]
struct Popup {
    pending_from: Option<String>,
    opened: Option<OpenedTab>,
}

#[derive(Default)]
struct State {
    mirrors: HashMap<String, Mirror>,
    agent_tabs: HashMap<String, AgentTabs>,
    popups: HashMap<String, Popup>,
    locks: HashMap<String, Arc<tokio::sync::Mutex<()>>>,
    marks: HashMap<String, (String, LoadState)>,
    console_names: HashMap<String, String>,
    crashes: HashMap<String, u64>,
    native_dialogs: HashMap<String, Instant>,
}

/// Everything the tools and the hooks share that needs no webview: the permission, the tab mirrors,
/// the agent's own tabs, popups and the per-session action lock.
pub struct BrowserAgentShared {
    pub access: BrowserAgentAccess,
    pub dialogs: DialogSlot,
    pub arms: ChooserArms,
    state: Mutex<State>,
    pins: Mutex<Arc<dyn AgentPins>>,
    sink: Mutex<Arc<dyn DialogSink>>,
    chord_registered: AtomicBool,
    popup_changed: Notify,
    activity: Notify,
}

impl Default for BrowserAgentShared {
    fn default() -> Self {
        Self::new()
    }
}

impl BrowserAgentShared {
    pub fn new() -> Self {
        Self::from_access(BrowserAgentAccess::new())
    }

    pub fn with_clock(clock: Arc<dyn Clock>) -> Self {
        Self::from_access(BrowserAgentAccess::with_clock(clock))
    }

    fn from_access(access: BrowserAgentAccess) -> Self {
        Self {
            access,
            dialogs: DialogSlot::new(),
            arms: ChooserArms::new(),
            state: Mutex::new(State::default()),
            pins: Mutex::new(Arc::new(LocalPins::default())),
            sink: Mutex::new(Arc::new(NoSink)),
            chord_registered: AtomicBool::new(false),
            popup_changed: Notify::new(),
            activity: Notify::new(),
        }
    }

    fn with<T>(&self, update: impl FnOnce(&mut State) -> T) -> T {
        update(&mut self.state.lock().unwrap_or_else(PoisonError::into_inner))
    }

    pub fn attach_pins(&self, pins: Arc<dyn AgentPins>) {
        *self.pins.lock().unwrap_or_else(PoisonError::into_inner) = pins;
    }

    pub fn attach_dialog_sink(&self, sink: Arc<dyn DialogSink>) {
        *self.sink.lock().unwrap_or_else(PoisonError::into_inner) = sink;
    }

    pub fn dialog_sink(&self) -> Arc<dyn DialogSink> {
        self.sink
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn pin_store(&self) -> Arc<dyn AgentPins> {
        self.pins
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub fn set_mirror(&self, session: &str, mirror: Mirror) {
        self.with(|state| {
            state.mirrors.insert(session.to_string(), mirror);
        });
    }

    pub fn mirror(&self, session: &str) -> Mirror {
        self.with(|state| state.mirrors.get(session).cloned().unwrap_or_default())
    }

    pub fn agent_tabs(&self, session: &str) -> AgentTabs {
        self.with(|state| state.agent_tabs.get(session).cloned().unwrap_or_default())
    }

    /// The pin follows the target: the new target is pinned and the one it replaces is not.
    pub fn set_target(&self, session: &str, tab: &str, opened_by_agent: bool) {
        let previous = self.with(|state| {
            let tabs = state.agent_tabs.entry(session.to_string()).or_default();
            let previous = tabs.target.replace(tab.to_string());
            if opened_by_agent {
                tabs.opened.insert(tab.to_string());
            }
            previous
        });
        let pins = self.pin_store();
        if let Some(previous) = previous.filter(|previous| previous != tab) {
            pins.set_pin(&previous, false);
        }
        pins.set_pin(tab, true);
    }

    /// The registry entry of a freshly created tab does not exist when `set_target` runs, so the
    /// pin is applied again once the tab is live.
    pub fn apply_pin(&self, session: &str, tab: &str) {
        if self.agent_tabs(session).target.as_deref() == Some(tab) {
            self.pin_store().set_pin(tab, true);
        }
    }

    pub fn forget_tab(&self, session: &str, tab: &str) {
        self.access.forget_tab(session, tab);
        self.with(|state| {
            if let Some(tabs) = state.agent_tabs.get_mut(session) {
                if tabs.target.as_deref() == Some(tab) {
                    tabs.target = None;
                }
                tabs.opened.remove(tab);
            }
        });
        self.pin_store().set_pin(tab, false);
        self.arms.clear(tab);
        if let Some(id) = self.dialogs.release_tab(tab) {
            self.dialog_sink().forget(id);
        }
    }

    pub fn session_of_tab(&self, tab: &str) -> Option<String> {
        self.with(|state| {
            state
                .mirrors
                .iter()
                .find(|(_, mirror)| mirror.tabs.iter().any(|entry| entry.tab_id == tab))
                .map(|(session, _)| session.clone())
        })
    }

    pub fn agent_tab_count(&self, session: &str) -> usize {
        self.with(|state| {
            let Some(tabs) = state.agent_tabs.get(session) else {
                return 0;
            };
            let mirror = state.mirrors.get(session);
            tabs.opened
                .iter()
                .filter(|id| mirror.is_some_and(|m| m.tabs.iter().any(|t| &t.tab_id == *id)))
                .count()
        })
    }

    /// While an agent action on `tab` is in flight the popup is the agent's; in the indicator
    /// tail it is the user's or the page's. A page can open popups in a loop, so one popup per
    /// action is accepted and the rest are swallowed, as is any popup past the tab cap.
    pub fn claim_popup(&self, tab: &str) -> PopupClaim {
        let Some(session) = self.session_of_tab(tab) else {
            return PopupClaim::NotAgent;
        };
        let acting = self.access.is_on(&session)
            && self.access.in_flight_tab(&session).as_deref() == Some(tab);
        if !acting {
            return PopupClaim::NotAgent;
        }
        if self.agent_tab_count(&session) >= MAX_AGENT_TABS {
            return PopupClaim::Swallow;
        }
        self.with(|state| {
            let popup = state.popups.entry(session).or_default();
            if popup.pending_from.is_some() || popup.opened.is_some() {
                return PopupClaim::Swallow;
            }
            popup.pending_from = Some(tab.to_string());
            PopupClaim::Accept
        })
    }

    pub fn tab_opened(&self, session: &str, from_tab: &str, tab_id: &str, url: &str) {
        if !self.access.is_on(session) {
            return;
        }
        self.set_target(session, tab_id, true);
        self.with(|state| {
            let popup = state.popups.entry(session.to_string()).or_default();
            popup.pending_from = Some(from_tab.to_string());
            popup.opened = Some(OpenedTab {
                tab_id: tab_id.to_string(),
                url: url.to_string(),
            });
        });
        self.popup_changed.notify_waiters();
    }

    pub fn clear_popup(&self, session: &str) {
        self.with(|state| {
            state.popups.remove(session);
        });
    }

    pub async fn wait_opened_tab(
        &self,
        session: &str,
        from_tab: &str,
        timeout: Duration,
    ) -> Option<OpenedTab> {
        let deadline = tokio::time::Instant::now() + timeout;
        loop {
            let changed = self.popup_changed.notified();
            tokio::pin!(changed);
            changed.as_mut().enable();
            let pending = self.with(|state| {
                let popup = state.popups.get_mut(session)?;
                if let Some(opened) = popup.opened.take() {
                    popup.pending_from = None;
                    return Some(Some(opened));
                }
                (popup.pending_from.as_deref() == Some(from_tab)).then_some(None)
            });
            match pending {
                Some(Some(opened)) => return Some(opened),
                None => return None,
                Some(None) => {}
            }
            if tokio::time::timeout_at(deadline, changed).await.is_err() {
                self.clear_popup(session);
                return None;
            }
        }
    }

    /// What the `script-dialog` handler calls: the id of the held dialog, or none when the native
    /// one must show. A dialog is held only while the permission is on and the agent acts on the tab.
    pub fn hold_script_dialog(
        &self,
        tab: &str,
        kind: DialogKind,
        message: &str,
        default_text: Option<&str>,
        now: Instant,
    ) -> Option<u64> {
        let (on, acting) = match self.session_of_tab(tab) {
            Some(session) => (
                self.access.is_on(&session),
                self.access.acting_tab(&session, now).as_deref() == Some(tab),
            ),
            None => (false, false),
        };
        match dialog_decision(on, acting) {
            DialogDecision::Handled => {
                let id = self.dialogs.hold(tab, kind, message, default_text, now);
                self.kick();
                Some(id)
            }
            DialogDecision::Native => {
                self.with(|state| state.native_dialogs.insert(tab.to_string(), now));
                None
            }
        }
    }

    #[cfg(test)]
    pub fn on_script_dialog(
        &self,
        tab: &str,
        kind: DialogKind,
        message: &str,
        default_text: Option<&str>,
        now: Instant,
    ) -> bool {
        self.hold_script_dialog(tab, kind, message, default_text, now)
            .is_some()
    }

    /// What the `run-file-chooser` handler calls: the paths to answer with, or none for the native chooser.
    pub fn on_file_chooser(&self, tab: &str, now: Instant) -> Option<Vec<std::path::PathBuf>> {
        self.on_file_chooser_selecting(tab, now, true)
    }

    /// An input without `multiple` takes one file, so the answer is cut to one and that count is
    /// what the tool reports as attached.
    pub fn on_file_chooser_selecting(
        &self,
        tab: &str,
        now: Instant,
        multiple: bool,
    ) -> Option<Vec<std::path::PathBuf>> {
        let on = self
            .session_of_tab(tab)
            .is_some_and(|session| self.access.is_on(&session));
        match chooser_decision(&self.arms, tab, on, now) {
            ChooserDecision::Handled(mut paths) => {
                if !multiple {
                    paths.truncate(1);
                }
                self.arms.note_answered(tab, paths.len());
                Some(paths)
            }
            ChooserDecision::Native => None,
        }
    }

    pub fn native_dialog_recent(&self, tab: &str, now: Instant) -> bool {
        self.with(|state| {
            state
                .native_dialogs
                .get(tab)
                .is_some_and(|at| now.saturating_duration_since(*at) < NATIVE_DIALOG_WINDOW)
        })
    }

    pub fn held_dialog_of(&self, session: &str) -> Option<DialogInfo> {
        let mirror = self.mirror(session);
        mirror
            .tabs
            .iter()
            .find_map(|tab| self.dialogs.info(&tab.tab_id))
    }

    pub fn pin(&self, tab: &str) {
        self.pin_store().set_pin(tab, true);
    }

    pub fn unpin_session(&self, session: &str) {
        let tabs: Vec<String> = self.with(|state| {
            let mut tabs: Vec<String> = state
                .mirrors
                .get(session)
                .map(|mirror| mirror.tabs.iter().map(|tab| tab.tab_id.clone()).collect())
                .unwrap_or_default();
            if let Some(target) = state.agent_tabs.get(session).and_then(|t| t.target.clone()) {
                tabs.push(target);
            }
            tabs
        });
        let pins = self.pin_store();
        for tab in tabs {
            pins.set_pin(&tab, false);
        }
    }

    pub fn pinned(&self) -> Vec<String> {
        let mut pins = self.pin_store().pinned_tabs();
        pins.sort();
        pins
    }

    pub fn set_console_name(&self, tab: &str, name: &str) {
        self.with(|state| {
            state
                .console_names
                .insert(tab.to_string(), name.to_string());
        });
    }

    #[cfg(test)]
    pub fn console_name(&self, tab: &str) -> Option<String> {
        self.with(|state| state.console_names.get(tab).cloned())
    }

    /// Counts the web process crashes of a tab: the runner compares it with the value it read
    /// before the action, so a crash during the action is visible on the first one. Only
    /// `clear_all` resets it, because a frontend reset closes every page and starts the counts over.
    #[cfg(target_os = "linux")]
    pub fn record_crash(&self, tab: &str) {
        self.with(|state| *state.crashes.entry(tab.to_string()).or_insert(0) += 1);
        if let Some(id) = self.dialogs.release_tab(tab) {
            self.dialog_sink().forget(id);
        }
    }

    pub fn crash_seq(&self, tab: &str) -> u64 {
        self.with(|state| state.crashes.get(tab).copied().unwrap_or(0))
    }

    pub fn clear_all(&self) {
        self.with(|state| {
            state.mirrors.clear();
            state.agent_tabs.clear();
            state.popups.clear();
            state.marks.clear();
            state.console_names.clear();
            state.crashes.clear();
            state.native_dialogs.clear();
        });
        for (_, info) in self.dialogs.held() {
            self.dialog_sink().answer(info.id, DialogAnswer::Dismiss);
        }
        self.dialogs.clear();
        self.arms.clear_all();
        let pins = self.pin_store();
        for tab in pins.pinned_tabs() {
            pins.set_pin(&tab, false);
        }
    }

    pub fn session_lock(&self, session: &str) -> Arc<tokio::sync::Mutex<()>> {
        self.with(|state| {
            state
                .locks
                .entry(session.to_string())
                .or_insert_with(|| Arc::new(tokio::sync::Mutex::new(())))
                .clone()
        })
    }

    pub fn close_session(&self, session: &str) {
        self.access.remove(session);
        self.with(|state| {
            state.mirrors.remove(session);
            state.agent_tabs.remove(session);
            state.popups.remove(session);
            state.locks.remove(session);
            state.marks.remove(session);
        });
    }

    pub fn swap_mark(&self, session: &str, tab: &str, current: LoadState) -> Option<LoadState> {
        self.with(|state| {
            state
                .marks
                .insert(session.to_string(), (tab.to_string(), current))
                .filter(|(previous_tab, _)| previous_tab == tab)
                .map(|(_, previous)| previous)
        })
    }

    /// True the first time it is asked after the chord was released, so the host registers it once.
    pub fn claim_chord(&self) -> bool {
        !self.chord_registered.swap(true, Ordering::SeqCst)
    }

    pub fn release_chord(&self) -> bool {
        self.chord_registered.swap(false, Ordering::SeqCst)
    }

    pub fn kick(&self) {
        self.activity.notify_one();
    }

    pub async fn kicked(&self) {
        self.activity.notified().await;
    }
}

pub fn state_payload(shared: &BrowserAgentShared, session: &str, now: Instant) -> Value {
    let active = shared.access.indicator(session, now) == Indicator::Active;
    let mut payload = json!({
        "session_id": session,
        "enabled": shared.access.is_on(session),
        "state": if active { "active" } else { "idle" },
    });
    if active && let Some(tab) = shared.access.acting_tab(session, now) {
        payload["tab_id"] = Value::String(tab);
    }
    if let Some(dialog) = shared.held_dialog_of(session) {
        payload["dialog"] = dialog.brief();
    }
    payload
}
