use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tokio::sync::Notify;

use super::access::{BrowserAgentAccess, Clock, Indicator};
use super::tabs::{AgentTabs, Mirror};
use crate::browser_webview::registry::LoadState;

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
    pins: HashSet<String>,
    popups: HashMap<String, Popup>,
    locks: HashMap<String, Arc<tokio::sync::Mutex<()>>>,
    marks: HashMap<String, (String, LoadState)>,
}

/// Everything the tools and the hooks share that needs no webview: the permission, the tab mirrors,
/// the agent's own tabs, popups and the per-session action lock.
pub struct BrowserAgentShared {
    pub access: BrowserAgentAccess,
    state: Mutex<State>,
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
            state: Mutex::new(State::default()),
            chord_registered: AtomicBool::new(false),
            popup_changed: Notify::new(),
            activity: Notify::new(),
        }
    }

    fn with<T>(&self, update: impl FnOnce(&mut State) -> T) -> T {
        update(&mut self.state.lock().unwrap_or_else(PoisonError::into_inner))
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

    pub fn set_target(&self, session: &str, tab: &str, opened_by_agent: bool) {
        self.with(|state| {
            let tabs = state.agent_tabs.entry(session.to_string()).or_default();
            tabs.target = Some(tab.to_string());
            if opened_by_agent {
                tabs.opened.insert(tab.to_string());
            }
        });
    }

    pub fn forget_tab(&self, session: &str, tab: &str) {
        self.with(|state| {
            if let Some(tabs) = state.agent_tabs.get_mut(session) {
                if tabs.target.as_deref() == Some(tab) {
                    tabs.target = None;
                }
                tabs.opened.remove(tab);
            }
            state.pins.remove(tab);
        });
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

    /// True only while an agent action on `tab` is in flight; in the indicator tail a popup is the user's or the page's.
    pub fn note_new_window(&self, tab: &str, _url: &str) -> bool {
        let Some(session) = self.session_of_tab(tab) else {
            return false;
        };
        let acting = self.access.is_on(&session)
            && self.access.in_flight_tab(&session).as_deref() == Some(tab);
        if acting {
            self.with(|state| {
                state.popups.insert(
                    session,
                    Popup {
                        pending_from: Some(tab.to_string()),
                        opened: None,
                    },
                );
            });
        }
        acting
    }

    pub fn tab_opened(&self, session: &str, from_tab: &str, tab_id: &str, url: &str) {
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

    pub fn pin(&self, tab: &str) {
        self.with(|state| {
            state.pins.insert(tab.to_string());
        });
    }

    pub fn unpin_session(&self, session: &str) {
        self.with(|state| {
            let mut tabs: Vec<String> = state
                .mirrors
                .get(session)
                .map(|mirror| mirror.tabs.iter().map(|tab| tab.tab_id.clone()).collect())
                .unwrap_or_default();
            if let Some(target) = state.agent_tabs.get(session).and_then(|t| t.target.clone()) {
                tabs.push(target);
            }
            for tab in tabs {
                state.pins.remove(&tab);
            }
        });
    }

    pub fn pinned(&self) -> Vec<String> {
        self.with(|state| {
            let mut pins: Vec<String> = state.pins.iter().cloned().collect();
            pins.sort();
            pins
        })
    }

    #[allow(dead_code)]
    pub fn set_console_name(&self, _tab: &str, _name: &str) {}

    #[allow(dead_code)]
    pub fn console_name(&self, _tab: &str) -> Option<String> {
        None
    }

    pub fn clear_all(&self) {
        self.with(|state| {
            state.mirrors.clear();
            state.agent_tabs.clear();
            state.pins.clear();
            state.popups.clear();
            state.marks.clear();
        });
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
    payload
}
