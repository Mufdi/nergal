use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Instant;

use super::bounds::Rect;
use super::crash_budget::{CrashAction, CrashBudget};
use super::focus::{Focus, FocusEffect, FocusEvent};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Desired {
    pub rect: Rect,
    pub visible: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryState {
    Placeholder,
    Pending,
    Live,
    Dormant,
    Closing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InsertOutcome {
    Inserted,
    AlreadyExists,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CreationVerdict {
    Proceed,
    Closing,
    Superseded,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoadState {
    pub loading: bool,
    pub load_seq: u64,
    pub commit_seq: u64,
    pub url_seq: u64,
}

#[derive(Debug, Clone)]
pub struct NewEntry {
    pub tab_id: String,
    pub label: String,
    pub session_id: String,
    pub workspace_id: String,
    pub url: String,
    pub seq: u64,
    pub desired: Desired,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recreation {
    pub tab_id: String,
    pub label: String,
    pub session_id: String,
    pub workspace_id: String,
    pub url: String,
    pub desired: Desired,
}

#[derive(Debug)]
pub struct Entry {
    pub label: String,
    pub session_id: String,
    pub workspace_id: String,
    pub state: EntryState,
    pub url: String,
    pub desired: Desired,
    pub last_seq: u64,
    pub focus: Focus,
    pub current_url: String,
    pub last_shown: Instant,
    pub loading: bool,
    pub load_seq: u64,
    pub commit_seq: u64,
    pub url_seq: u64,
    pub agent_leases: u32,
    pub agent_pin: bool,
    pub crash: CrashBudget,
    pub crashed: bool,
}

#[derive(Default)]
struct Inner {
    entries: HashMap<String, Entry>,
    epoch: u64,
}

#[derive(Default)]
pub struct BrowserWebviewRegistry {
    inner: Mutex<Inner>,
}

impl BrowserWebviewRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    #[cfg(test)]
    pub fn lock_is_free(&self) -> bool {
        self.inner.try_lock().is_ok()
    }

    pub fn insert_pending(&self, _new: NewEntry) -> InsertOutcome {
        InsertOutcome::AlreadyExists
    }

    pub fn upsert_desired(&self, _tab: &str, _seq: u64, _rect: Rect, _visible: bool) -> bool {
        false
    }

    pub fn apply_state_if_newer(&self, _tab: &str, _seq: u64, _rect: Rect, _visible: bool) -> bool {
        false
    }

    pub fn desired(&self, _tab: &str) -> Option<Desired> {
        None
    }

    pub fn set_url(&self, _tab: &str, _url: &str) -> bool {
        false
    }

    pub fn url(&self, _tab: &str) -> Option<String> {
        None
    }

    pub fn state(&self, _tab: &str) -> Option<EntryState> {
        None
    }

    pub fn mark_live(&self, _tab: &str) -> bool {
        false
    }

    pub fn mark_dormant(&self, _tab: &str) -> bool {
        false
    }

    pub fn mark_closing(&self, _tab: &str) -> bool {
        false
    }

    pub fn finish_creation(&self, _tab: &str, _epoch: u64) -> CreationVerdict {
        CreationVerdict::Superseded
    }

    pub fn begin_recreation(&self, _tab: &str) -> Option<Recreation> {
        None
    }

    pub fn remove(&self, _tab: &str) -> Option<String> {
        None
    }

    pub fn remove_session(&self, _session_id: &str) -> Vec<String> {
        Vec::new()
    }

    pub fn drain_all(&self) -> Vec<String> {
        Vec::new()
    }

    pub fn epoch(&self) -> u64 {
        0
    }

    pub fn exists(&self, _tab: &str) -> bool {
        false
    }

    pub fn label_of(&self, _tab: &str) -> Option<String> {
        None
    }

    pub fn tab_for_label(&self, _label: &str) -> Option<String> {
        None
    }

    pub fn set_current_url(&self, _tab: &str, _url: &str) -> bool {
        false
    }

    pub fn current_url(&self, _tab: &str) -> Option<String> {
        None
    }

    pub fn bump_commit(&self, _tab: &str) -> u64 {
        0
    }

    pub fn mark_load(&self, _tab: &str, _loading: bool) {}

    pub fn load_state(&self, _tab: &str) -> Option<LoadState> {
        None
    }

    pub fn apply_focus(&self, _tab: &str, _event: FocusEvent) -> FocusEffect {
        FocusEffect::None
    }

    pub fn focus(&self, _tab: &str) -> Option<Focus> {
        None
    }

    pub fn mark_shown(&self, _tab: &str, _at: Instant) {}

    pub fn live_count(&self) -> usize {
        0
    }

    pub fn evict_candidate(&self) -> Option<String> {
        None
    }

    pub fn set_agent_leases(&self, _tab: &str, _leases: u32) {}

    pub fn agent_leases(&self, _tab: &str) -> u32 {
        0
    }

    pub fn set_agent_pin(&self, _tab: &str, _pinned: bool) {}

    pub fn record_crash(&self, _tab: &str, _now: Instant) -> Option<CrashAction> {
        None
    }

    pub fn is_crashed(&self, _tab: &str) -> bool {
        false
    }
}
