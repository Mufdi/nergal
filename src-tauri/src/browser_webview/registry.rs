use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use super::bounds::Rect;
use super::crash_budget::{CrashAction, CrashBudget, crash_page_url};
use super::focus::{self, Focus, FocusEffect, FocusEvent};
use super::key_filter::{Chord, ChordKind, ChordSet, Decision, KeyedChord, decide, decide_keyed};
use super::visibility::{Visibility, effective_visibility, focus_event_for_transition};

const LIVE_CAP: usize = 12;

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

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CloseAction {
    Nothing,
    /// The webview is still being built; `finish_creation` closes it.
    AfterCreation,
    Close(String),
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
    pub generation: u64,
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
    pub page_title: String,
    pub agent_leases: u32,
    pub agent_pin: bool,
    pub crash: CrashBudget,
    pub crashed: bool,
    pub applied: Visibility,
    pub overlay_hint: bool,
    pub generation: u64,
    pub recreated: bool,
    pub last_visible_rect: Option<Rect>,
}

impl Entry {
    fn blank(state: EntryState, desired: Desired, last_seq: u64) -> Self {
        Self {
            label: String::new(),
            session_id: String::new(),
            workspace_id: String::new(),
            state,
            url: String::new(),
            desired,
            last_seq,
            focus: Focus::Host,
            current_url: String::new(),
            last_shown: Instant::now(),
            loading: false,
            load_seq: 0,
            commit_seq: 0,
            url_seq: 0,
            page_title: String::new(),
            agent_leases: 0,
            agent_pin: false,
            crash: CrashBudget::new(),
            crashed: false,
            applied: Visibility::Hidden,
            overlay_hint: false,
            generation: 0,
            recreated: false,
            last_visible_rect: None,
        }
    }

    fn pending(new: NewEntry, desired: Desired, last_seq: u64) -> Self {
        Self {
            label: new.label,
            session_id: new.session_id,
            workspace_id: new.workspace_id,
            url: new.url,
            ..Self::blank(EntryState::Pending, desired, last_seq)
        }
    }

    fn has_webview_slot(&self) -> bool {
        matches!(
            self.state,
            EntryState::Pending | EntryState::Live | EntryState::Dormant
        )
    }

    fn load_url(&self) -> String {
        if self.current_url.is_empty() {
            self.url.clone()
        } else {
            self.current_url.clone()
        }
    }
}

const MIN_LAYOUT_W: i32 = 200;
const MIN_LAYOUT_H: i32 = 150;
const DEFAULT_LAYOUT: (i32, i32) = (1280, 800);

fn fits_layout(rect: Rect) -> bool {
    rect.w >= MIN_LAYOUT_W && rect.h >= MIN_LAYOUT_H
}

/// A parked page keeps laying out at a real size, so a collapsed panel does not reflow it into a
/// sliver and its scripts keep measuring a usable viewport.
fn parked_rect(entry: &Entry) -> Rect {
    let desired = entry.desired.rect;
    if fits_layout(desired) {
        return desired;
    }
    let (w, h) = entry
        .last_visible_rect
        .map_or(DEFAULT_LAYOUT, |rect| (rect.w, rect.h));
    Rect { w, h, ..desired }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApplyPlan {
    pub label: String,
    pub visibility: Visibility,
    pub rect: Rect,
    pub focus_event: Option<FocusEvent>,
}

#[derive(Default)]
struct Inner {
    entries: HashMap<String, Entry>,
    epoch: u64,
    generation: u64,
    chords: ChordSet,
    keyed_chords: Vec<KeyedChord>,
}

type Gates = Mutex<HashMap<String, Arc<Mutex<()>>>>;

#[derive(Default)]
pub struct BrowserWebviewRegistry {
    inner: Mutex<Inner>,
    creation_gates: Gates,
    apply_gates: Gates,
}

fn gate_for(gates: &Gates, tab: &str) -> Arc<Mutex<()>> {
    gates
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .entry(tab.to_string())
        .or_default()
        .clone()
}

impl BrowserWebviewRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn with_slot<T>(&self, tab: &str, f: impl FnOnce(&mut Entry) -> T) -> Option<T> {
        let mut inner = self.lock();
        inner
            .entries
            .get_mut(tab)
            .filter(|entry| entry.has_webview_slot())
            .map(f)
    }

    #[cfg(test)]
    pub fn lock_is_free(&self) -> bool {
        self.inner.try_lock().is_ok()
    }

    /// Serializes everything that creates or closes the host view of one tab, so a
    /// superseded creation can never close or collide with its successor's view.
    pub fn creation_gate(&self, tab: &str) -> Arc<Mutex<()>> {
        gate_for(&self.creation_gates, tab)
    }

    /// Serializes host applies per tab; each one re-reads the newest desired state
    /// after acquiring it, so the last apply always matches the newest state.
    pub fn apply_gate(&self, tab: &str) -> Arc<Mutex<()>> {
        gate_for(&self.apply_gates, tab)
    }

    // Production goes through `open_pending`; the tests call this one.
    #[allow(dead_code)]
    pub fn insert_pending(&self, new: NewEntry) -> InsertOutcome {
        self.open_pending(new).0
    }

    /// The generation identifies this creation: a later entry for the same tab gets a
    /// different one, so a stale creation cannot touch it.
    pub fn open_pending(&self, new: NewEntry) -> (InsertOutcome, u64) {
        let mut inner = self.lock();
        let (desired, seq) = match inner.entries.get(&new.tab_id) {
            None => (new.desired, new.seq),
            Some(existing) if existing.state == EntryState::Placeholder => {
                let desired = if existing.last_seq > new.seq {
                    existing.desired
                } else {
                    new.desired
                };
                (desired, existing.last_seq.max(new.seq))
            }
            Some(_) => return (InsertOutcome::AlreadyExists, 0),
        };
        inner.generation += 1;
        let generation = inner.generation;
        let tab = new.tab_id.clone();
        let mut entry = Entry::pending(new, desired, seq);
        entry.generation = generation;
        inner.entries.insert(tab, entry);
        (InsertOutcome::Inserted, generation)
    }

    pub fn upsert_desired(&self, tab: &str, seq: u64, rect: Rect, visible: bool) -> bool {
        let mut inner = self.lock();
        match inner.entries.get_mut(tab) {
            None => {
                let desired = Desired { rect, visible };
                inner.entries.insert(
                    tab.to_string(),
                    Entry::blank(EntryState::Placeholder, desired, seq),
                );
                true
            }
            Some(entry) => Self::set_desired_if_newer(entry, seq, rect, visible),
        }
    }

    fn set_desired_if_newer(entry: &mut Entry, seq: u64, rect: Rect, visible: bool) -> bool {
        if entry.state == EntryState::Closing || seq <= entry.last_seq {
            return false;
        }
        entry.last_seq = seq;
        entry.desired = Desired { rect, visible };
        true
    }

    // Production goes through `upsert_desired` and `begin_apply`; the tests call this one.
    #[allow(dead_code)]
    pub fn apply_state_if_newer(&self, tab: &str, seq: u64, rect: Rect, visible: bool) -> bool {
        let mut inner = self.lock();
        inner
            .entries
            .get_mut(tab)
            .is_some_and(|entry| Self::set_desired_if_newer(entry, seq, rect, visible))
    }

    pub fn desired(&self, tab: &str) -> Option<Desired> {
        self.lock().entries.get(tab).map(|entry| entry.desired)
    }

    /// A live entry only records the request: the tracked URL moves when the engine
    /// reports it, so a refused navigation never becomes what a recreation loads.
    /// Without an engine (`Pending`, `Dormant`) the request is the tracked URL.
    pub fn set_url(&self, tab: &str, url: &str) -> bool {
        self.with_slot(tab, |entry| {
            entry.url = url.to_string();
            if entry.state != EntryState::Live {
                Self::track_url(entry, url);
            }
        })
        .is_some()
    }

    fn track_url(entry: &mut Entry, url: &str) -> bool {
        if entry.current_url == url {
            return false;
        }
        entry.current_url = url.to_string();
        entry.url_seq += 1;
        true
    }

    pub fn url(&self, tab: &str) -> Option<String> {
        self.with_slot(tab, |entry| entry.load_url())
    }

    pub fn state(&self, tab: &str) -> Option<EntryState> {
        self.lock().entries.get(tab).map(|entry| entry.state)
    }

    // Production goes through `finish_creation`; the tests call this one.
    #[allow(dead_code)]
    pub fn mark_live(&self, tab: &str) -> bool {
        self.with_slot(tab, |entry| match entry.state {
            EntryState::Pending | EntryState::Live => {
                entry.state = EntryState::Live;
                true
            }
            _ => false,
        })
        .unwrap_or(false)
    }

    // Production goes through `claim_eviction`; the tests call this one.
    #[allow(dead_code)]
    pub fn mark_dormant(&self, tab: &str) -> bool {
        self.with_slot(tab, |entry| {
            if entry.state != EntryState::Live {
                return false;
            }
            entry.state = EntryState::Dormant;
            entry.applied = Visibility::Hidden;
            entry.focus = Focus::Host;
            entry.loading = false;
            true
        })
        .unwrap_or(false)
    }

    // Production goes through `begin_close`; the tests call this one.
    #[allow(dead_code)]
    pub fn mark_closing(&self, tab: &str) -> bool {
        let mut inner = self.lock();
        let Some(state) = inner.entries.get(tab).map(|entry| entry.state) else {
            return false;
        };
        match state {
            EntryState::Placeholder => {
                inner.entries.remove(tab);
                false
            }
            EntryState::Pending | EntryState::Live | EntryState::Dormant => {
                if let Some(entry) = inner.entries.get_mut(tab) {
                    entry.state = EntryState::Closing;
                }
                true
            }
            EntryState::Closing => false,
        }
    }

    pub fn begin_close(&self, tab: &str) -> CloseAction {
        let mut inner = self.lock();
        let Some(state) = inner.entries.get(tab).map(|entry| entry.state) else {
            return CloseAction::Nothing;
        };
        match state {
            EntryState::Pending => {
                if let Some(entry) = inner.entries.get_mut(tab) {
                    entry.state = EntryState::Closing;
                }
                CloseAction::AfterCreation
            }
            EntryState::Live => inner
                .entries
                .remove(tab)
                .map_or(CloseAction::Nothing, |entry| {
                    CloseAction::Close(entry.label)
                }),
            EntryState::Dormant | EntryState::Placeholder => {
                inner.entries.remove(tab);
                CloseAction::Nothing
            }
            EntryState::Closing => CloseAction::Nothing,
        }
    }

    // Production goes through `finish_creation_for`; the tests call this one.
    #[allow(dead_code)]
    pub fn finish_creation(&self, tab: &str, epoch: u64) -> CreationVerdict {
        self.finish(tab, epoch, None)
    }

    pub fn finish_creation_for(&self, tab: &str, epoch: u64, generation: u64) -> CreationVerdict {
        self.finish(tab, epoch, Some(generation))
    }

    fn finish(&self, tab: &str, epoch: u64, generation: Option<u64>) -> CreationVerdict {
        let mut inner = self.lock();
        let current_epoch = inner.epoch;
        let Some((state, entry_generation)) = inner
            .entries
            .get(tab)
            .map(|entry| (entry.state, entry.generation))
        else {
            return CreationVerdict::Superseded;
        };
        if generation.is_some_and(|expected| expected != entry_generation) {
            return CreationVerdict::Superseded;
        }
        if state == EntryState::Closing {
            inner.entries.remove(tab);
            return CreationVerdict::Closing;
        }
        if current_epoch != epoch || state != EntryState::Pending {
            return CreationVerdict::Superseded;
        }
        if let Some(entry) = inner.entries.get_mut(tab) {
            entry.state = EntryState::Live;
        }
        CreationVerdict::Proceed
    }

    /// Undoes what a failed creation of this generation did: a fresh open leaves no
    /// entry, a recreation goes back to `Dormant` with its URL and sequences intact.
    pub fn fail_creation(&self, tab: &str, generation: u64) {
        let mut inner = self.lock();
        let Some(entry) = inner.entries.get_mut(tab) else {
            return;
        };
        let owned = entry.has_webview_slot() || entry.state == EntryState::Closing;
        if entry.generation != generation || !owned {
            return;
        }
        if entry.recreated && entry.state != EntryState::Closing {
            entry.state = EntryState::Dormant;
            entry.applied = Visibility::Hidden;
            entry.focus = Focus::Host;
            entry.loading = false;
        } else {
            inner.entries.remove(tab);
        }
    }

    pub fn begin_recreation(&self, tab: &str) -> Option<Recreation> {
        let mut inner = self.lock();
        let generation = inner.generation + 1;
        let recreation = inner
            .entries
            .get_mut(tab)
            .filter(|entry| entry.has_webview_slot())
            .and_then(|entry| {
                if entry.state != EntryState::Dormant
                    || !(entry.desired.visible || entry.agent_leases > 0)
                {
                    return None;
                }
                entry.state = EntryState::Pending;
                entry.recreated = true;
                entry.generation = generation;
                Some(Recreation {
                    tab_id: tab.to_string(),
                    label: entry.label.clone(),
                    session_id: entry.session_id.clone(),
                    workspace_id: entry.workspace_id.clone(),
                    url: entry.load_url(),
                    desired: entry.desired,
                    generation,
                })
            });
        if recreation.is_some() {
            inner.generation = generation;
        }
        recreation
    }

    // Production fails a creation through `fail_creation`; the tests call this one.
    #[allow(dead_code)]
    pub fn remove(&self, tab: &str) -> Option<String> {
        self.lock()
            .entries
            .remove(tab)
            .map(|entry| entry.label)
            .filter(|label| !label.is_empty())
    }

    /// A placeholder carries no session, so a session close drops them all; a tab of
    /// another session that is still opening only loses its early state until the
    /// next `set_state`.
    pub fn remove_session(&self, session_id: &str) -> Vec<String> {
        let mut inner = self.lock();
        inner
            .entries
            .retain(|_, entry| entry.state != EntryState::Placeholder);
        let tabs: Vec<String> = inner
            .entries
            .iter()
            .filter(|(_, entry)| entry.has_webview_slot() && entry.session_id == session_id)
            .map(|(tab, _)| tab.clone())
            .collect();
        tabs.iter()
            .filter_map(|tab| inner.entries.remove(tab))
            .map(|entry| entry.label)
            .collect()
    }

    pub fn drain_all(&self) -> Vec<String> {
        let mut inner = self.lock();
        inner.epoch += 1;
        std::mem::take(&mut inner.entries)
            .into_values()
            .map(|entry| entry.label)
            .filter(|label| !label.is_empty())
            .collect()
    }

    pub fn epoch(&self) -> u64 {
        self.lock().epoch
    }

    pub fn exists(&self, tab: &str) -> bool {
        self.with_slot(tab, |_| ()).is_some()
    }

    pub fn label_of(&self, tab: &str) -> Option<String> {
        self.with_slot(tab, |entry| entry.label.clone())
    }

    pub fn tab_for_label(&self, label: &str) -> Option<String> {
        self.lock()
            .entries
            .iter()
            .find(|(_, entry)| entry.has_webview_slot() && entry.label == label)
            .map(|(tab, _)| tab.clone())
    }

    /// Production path. Only the crash page the layout module loads itself is refused:
    /// adopting it would make a later reload or recreation load the error page, while
    /// any other `data:` page is a page the user really reached.
    pub fn adopt_page_url(&self, tab: &str, url: &str) -> bool {
        self.with_slot(tab, |entry| {
            if url == crash_page_url() || (entry.crashed && url.starts_with("data:")) {
                return false;
            }
            let changed = Self::track_url(entry, url);
            if changed {
                entry.crashed = false;
            }
            changed
        })
        .unwrap_or(false)
    }

    // The locked registry tests pin this stricter variant that refuses every `data:` URL.
    #[allow(dead_code)]
    pub fn set_current_url(&self, tab: &str, url: &str) -> bool {
        if url.starts_with("data:") {
            return false;
        }
        self.with_slot(tab, |entry| {
            let changed = Self::track_url(entry, url);
            if changed {
                entry.crashed = false;
            }
            changed
        })
        .unwrap_or(false)
    }

    pub fn current_url(&self, tab: &str) -> Option<String> {
        self.url(tab)
    }

    /// Set by the engine's page events, so it never lags the frontend's mirror.
    pub fn set_page_title(&self, tab: &str, title: &str) {
        self.with_slot(tab, |entry| entry.page_title = title.to_string());
    }

    pub fn page_title(&self, tab: &str) -> Option<String> {
        self.with_slot(tab, |entry| entry.page_title.clone())
    }

    pub fn bump_commit(&self, tab: &str) -> u64 {
        self.with_slot(tab, |entry| {
            entry.commit_seq += 1;
            entry.page_title.clear();
            entry.commit_seq
        })
        .unwrap_or(0)
    }

    pub fn mark_load(&self, tab: &str, loading: bool) {
        self.with_slot(tab, |entry| {
            entry.loading = loading;
            if !loading {
                entry.load_seq += 1;
            }
        });
    }

    pub fn load_state(&self, tab: &str) -> Option<LoadState> {
        self.with_slot(tab, |entry| LoadState {
            loading: entry.loading,
            load_seq: entry.load_seq,
            commit_seq: entry.commit_seq,
            url_seq: entry.url_seq,
        })
    }

    pub fn apply_focus(&self, tab: &str, event: FocusEvent) -> FocusEffect {
        self.with_slot(tab, |entry| {
            let (next, effect) = focus::step(entry.focus, event);
            entry.focus = next;
            effect
        })
        .unwrap_or(FocusEffect::None)
    }

    /// Reads and steps the focus state under one lock, so a page focus event racing the
    /// dialog cannot slip between the check and the transition.
    pub fn hold_page_focus(&self, tab: &str) -> bool {
        self.with_slot(tab, |entry| {
            if entry.focus != Focus::Page {
                return false;
            }
            entry.focus = focus::step(entry.focus, FocusEvent::Intercept(ChordKind::Overlay)).0;
            true
        })
        .unwrap_or(false)
    }

    // Only the tests read the focus state back.
    #[allow(dead_code)]
    pub fn focus(&self, tab: &str) -> Option<Focus> {
        self.with_slot(tab, |entry| entry.focus)
    }

    // `begin_apply` stamps the shown time in production; the tests set it directly.
    #[allow(dead_code)]
    pub fn mark_shown(&self, tab: &str, at: Instant) {
        self.with_slot(tab, |entry| entry.last_shown = at);
    }

    // Only the tests count live entries.
    #[allow(dead_code)]
    pub fn live_count(&self) -> usize {
        self.lock()
            .entries
            .values()
            .filter(|entry| entry.state == EntryState::Live)
            .count()
    }

    /// True when the cap is reached and nothing can be evicted to make room, so the agent's
    /// creation must refuse where a user's open goes one over.
    pub fn saturated_by_protected(&self) -> bool {
        let inner = self.lock();
        let live = inner
            .entries
            .values()
            .filter(|entry| entry.state == EntryState::Live)
            .count();
        live >= LIVE_CAP && Self::pick_victim(&inner).is_none()
    }

    pub fn evict_candidate(&self) -> Option<String> {
        Self::pick_victim(&self.lock())
    }

    fn pick_victim(inner: &Inner) -> Option<String> {
        let live = inner
            .entries
            .iter()
            .filter(|(_, entry)| entry.state == EntryState::Live);
        if live.clone().count() < LIVE_CAP {
            return None;
        }
        live.filter(|(_, entry)| Self::evictable(entry))
            .min_by(|(a_tab, a), (b_tab, b)| (a.last_shown, a_tab).cmp(&(b.last_shown, b_tab)))
            .map(|(tab, _)| tab.clone())
    }

    fn evictable(entry: &Entry) -> bool {
        entry.state == EntryState::Live
            && !entry.desired.visible
            && entry.agent_leases == 0
            && !entry.agent_pin
    }

    /// Re-checks the victim and marks it `Dormant` under one lock, so a tab that was
    /// shown, leased or pinned after `evict_candidate` picked it is never closed.
    pub fn claim_eviction(&self, tab: &str) -> Option<String> {
        let mut inner = self.lock();
        let live = inner
            .entries
            .values()
            .filter(|entry| entry.state == EntryState::Live)
            .count();
        if live < LIVE_CAP {
            return None;
        }
        let entry = inner.entries.get_mut(tab).filter(|e| Self::evictable(e))?;
        entry.state = EntryState::Dormant;
        entry.applied = Visibility::Hidden;
        entry.focus = Focus::Host;
        entry.loading = false;
        Some(entry.label.clone())
    }

    pub fn restore_evicted(&self, tab: &str) {
        self.with_slot(tab, |entry| {
            if entry.state == EntryState::Dormant {
                entry.state = EntryState::Live;
            }
        });
    }

    #[cfg(test)]
    pub fn set_agent_leases(&self, tab: &str, leases: u32) {
        self.with_slot(tab, |entry| entry.agent_leases = leases);
    }

    /// An increment and a saturating decrement under the registry lock: a plain setter would lose
    /// a count when two callers race. Both return the count after the change, 0 for an unknown tab.
    pub fn add_lease(&self, tab: &str) -> u32 {
        self.with_slot(tab, |entry| {
            entry.agent_leases = entry.agent_leases.saturating_add(1);
            entry.agent_leases
        })
        .unwrap_or(0)
    }

    pub fn release_lease(&self, tab: &str) -> u32 {
        self.with_slot(tab, |entry| {
            entry.agent_leases = entry.agent_leases.saturating_sub(1);
            entry.agent_leases
        })
        .unwrap_or(0)
    }

    #[cfg(test)]
    pub fn agent_leases(&self, tab: &str) -> u32 {
        self.with_slot(tab, |entry| entry.agent_leases).unwrap_or(0)
    }

    pub fn set_agent_pin(&self, tab: &str, pinned: bool) {
        self.with_slot(tab, |entry| entry.agent_pin = pinned);
    }

    pub fn agent_pinned_tabs(&self) -> Vec<String> {
        self.lock()
            .entries
            .iter()
            .filter(|(_, entry)| entry.agent_pin)
            .map(|(tab, _)| tab.clone())
            .collect()
    }

    pub fn record_crash(&self, tab: &str, now: Instant) -> Option<CrashAction> {
        self.with_slot(tab, |entry| {
            let action = entry.crash.on_crash(now);
            if matches!(action, CrashAction::CrashPage(_)) {
                entry.crashed = true;
            }
            action
        })
    }

    pub fn is_crashed(&self, tab: &str) -> bool {
        self.with_slot(tab, |entry| entry.crashed).unwrap_or(false)
    }

    pub fn clear_crashed(&self, tab: &str) {
        self.with_slot(tab, |entry| entry.crashed = false);
    }

    pub fn set_overlay_hint(&self, tab: &str, overlay: bool) {
        self.with_slot(tab, |entry| entry.overlay_hint = overlay);
    }

    /// Reads the desired state and records it as applied in one lock, so the focus
    /// transition it returns is computed against exactly what the host last showed.
    pub fn begin_apply(&self, tab: &str, now: Instant) -> Option<ApplyPlan> {
        self.with_slot(tab, |entry| {
            if entry.state != EntryState::Live {
                return None;
            }
            let visibility = effective_visibility(entry.desired.visible, entry.agent_leases);
            let focus_event =
                focus_event_for_transition(entry.applied, visibility, entry.overlay_hint);
            entry.applied = visibility;
            if visibility == Visibility::Visible {
                entry.last_shown = now;
                if fits_layout(entry.desired.rect) {
                    entry.last_visible_rect = Some(entry.desired.rect);
                }
            }
            let rect = if visibility == Visibility::Parked {
                parked_rect(entry)
            } else {
                entry.desired.rect
            };
            Some(ApplyPlan {
                label: entry.label.clone(),
                visibility,
                rect,
                focus_event,
            })
        })
        .flatten()
    }

    pub fn set_chords(&self, chords: ChordSet) {
        self.lock().chords = chords;
    }

    pub fn set_keyed_chords(&self, keyed: Vec<KeyedChord>) {
        self.lock().keyed_chords = keyed;
    }

    pub fn decide_chord_for_key(&self, chord: &Chord, key: Option<char>) -> Decision {
        let inner = self.lock();
        match decide(&inner.chords, chord) {
            Decision::Pass => decide_keyed(&inner.keyed_chords, chord, key),
            intercepted => intercepted,
        }
    }
}
