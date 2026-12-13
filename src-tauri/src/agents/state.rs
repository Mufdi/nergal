//! Runtime state shared between the hook dispatcher, session lifecycle
//! commands, and (eventually) the frontend bridge: a registry of installed
//! adapters plus a cache of `nergal_session_id → AgentId` mappings and the set
//! of sessions with a live PTY.
//!
//! The cache is the hot-path resolution mechanism. Hook events arrive with a
//! `nergal_session_id` and the dispatcher needs to know which adapter the
//! session belongs to without round-tripping the DB on every event. The cache
//! is populated by [`SessionLifecycle::register_session`] **before** the PTY
//! spawn (Decision 9), so the SessionStart hook never races the entry. It says
//! nothing about liveness: a late hook can register a session whose PTY is
//! gone. Liveness lives in `live_ptys`, owned by the PTY lifecycle.

use std::sync::Arc;

use dashmap::DashMap;
use dashmap::mapref::entry::Entry;
use parking_lot::Mutex;
use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};

use super::AgentId;
use super::EventSink;
use super::claude_code::ClaudeCodeAdapter;
use super::registry::AgentRegistry;
use super::{ResumeTraits, SessionProbe};
use crate::hooks::events::HookEvent;
use crate::terminal::program_status::{ProgramStatus, ReportAction, RootState};

/// `(background_tasks, session_crons)` captured from a Stop payload, stored as
/// raw JSON values (pass-through, tolerant of CC shape drift).
pub type SessionBackground = (Vec<serde_json::Value>, Vec<serde_json::Value>);

/// One recently touched file plus the tool that touched it (`Read`, `Edit`,
/// `Bash`, …), surfaced in the MCP descriptor so an observer sees *how* the
/// other agent is using each path, not just which paths.
#[derive(Clone, Debug, serde::Serialize)]
pub struct TouchedFile {
    pub path: String,
    pub tool: String,
}

/// Live activity snapshot the hook dispatcher keeps per session and the MCP
/// descriptor reads for freshness. Mirrors the frontend `modeMapAtom` +
/// attention state; supersedes the frozen DB `Session.status`/`updated_at`.
#[derive(Clone, Debug)]
pub struct SessionActivity {
    /// `running` | `idle` | `needs_attention`.
    pub mode: String,
    pub last_activity: u64,
    /// What the session is blocked on while `needs_attention` (the permission
    /// prompt, the question, the plan review); `None` otherwise.
    pub waiting_for: Option<String>,
}

/// Root status of a session (OSC 7501) with the PTY that reported it, so the EOF of an
/// older PTY cannot remove the status of the newer one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwnedStatus {
    pub pty_id: String,
    pub status: ProgramStatus,
    pub set_at: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StatusChange {
    pub previous: Option<ProgramStatus>,
    pub current: Option<ProgramStatus>,
}

pub fn combined_mode(
    hook: Option<&SessionActivity>,
    root: Option<&OwnedStatus>,
) -> (String, Option<String>, Option<u64>) {
    let hook_attention = hook.is_some_and(|h| h.mode == "needs_attention");
    let hook_waiting = hook.and_then(|h| h.waiting_for.clone());
    let last = match (hook.map(|h| h.last_activity), root.map(|r| r.set_at)) {
        (Some(a), Some(b)) => Some(a.max(b)),
        (a, b) => a.or(b),
    };
    let Some(root) = root else {
        return match hook {
            Some(h) => (h.mode.clone(), hook_waiting, last),
            None => (String::new(), None, None),
        };
    };
    let status = &root.status;
    if status.state == RootState::Blocked {
        let waiting = match status.msg.as_deref().filter(|m| !m.is_empty()) {
            Some(msg) => msg.chars().take(200).collect(),
            None => match status.kind.as_deref() {
                Some("permission") => "permission".to_string(),
                Some("question") => "question".to_string(),
                Some("auth") => "login".to_string(),
                _ => "dialog".to_string(),
            },
        };
        return ("needs_attention".to_string(), Some(waiting), last);
    }
    if hook_attention {
        return ("needs_attention".to_string(), hook_waiting, last);
    }
    let mode = if status.state == RootState::Working {
        "running"
    } else {
        "idle"
    };
    (mode.to_string(), None, last)
}

/// Shared agent runtime state. Cheap to clone the inner `Arc`s.
#[derive(Clone)]
pub struct AgentRuntimeState {
    pub registry: Arc<AgentRegistry>,
    /// `nergal_session_id` (the UUID nergal assigns to a session) → adapter id.
    pub agent_id_cache: Arc<DashMap<String, AgentId>>,
    /// Typed handle to the CC adapter. The hook dispatcher and a few CC-
    /// specific commands need to call CC-only methods (registering pending
    /// FIFO paths from PlanReview / AskUser hook events). Going through
    /// `Arc<dyn AgentAdapter>` would require downcasting; keeping a typed
    /// `Arc<ClaudeCodeAdapter>` here is the ergonomic alternative for the
    /// foundation. Other adapters keep their typed handles in their own
    /// state when they need analogous side-channels.
    pub claude_code: Arc<ClaudeCodeAdapter>,
    /// Sender that adapter `start_event_pump` calls feed into when emitting
    /// translated [`HookEvent`]s. The runtime spawns a consumer task at
    /// startup (lib.rs) that drains the receiver and routes events through
    /// the existing dispatcher logic so the same Tauri events fire as for
    /// CC sessions.
    pub event_sink: EventSink,
    /// One-shot slot holding the receiver until the runtime takes it. Wrapped
    /// in a sync mutex (rare access, no need for tokio::Mutex).
    event_receiver: Arc<Mutex<Option<UnboundedReceiver<HookEvent>>>>,
    /// `claude_code_session_id → nergal_session_id` side map for MCP identity
    /// resolution (a shim may know only CC's own id). Torn down alongside
    /// [`Self::forget_session`]. Empty until a CC id is learned; the primary
    /// path is the inherited `NERGAL_SESSION_ID` env hint validated directly
    /// against `agent_id_cache`.
    pub cc_session_map: Arc<DashMap<String, String>>,
    /// `nergal_session_id → (background_tasks, session_crons)` captured from
    /// CC `Stop`/`SubagentStop` payloads (v2.1.150). Stored as raw JSON values
    /// (pass-through, tolerant of CC shape drift) and surfaced in the MCP
    /// session descriptor. Cleared on [`Self::forget_session`].
    session_background: Arc<DashMap<String, SessionBackground>>,
    /// `nergal_session_id → (live_mode, last_activity_epoch_secs)`. The hook
    /// dispatcher records here on every agent-meaningful event; the MCP
    /// descriptor reads it for freshness. The DB `Session.status`/`updated_at`
    /// columns only move on lifecycle mutations (creation, rename, branch) and
    /// never during a turn, so they can't answer "is this session working right
    /// now". Mirrors the frontend `modeMapAtom`. Cleared on
    /// [`Self::forget_session`].
    session_activity: Arc<DashMap<String, SessionActivity>>,
    /// `nergal_session_id → recently touched file paths`, most-recent-first,
    /// deduped, bounded to [`Self::RECENT_FILES_CAP`]. Fed from tool events that
    /// name a file (reads included — cross-session awareness wants "what is the
    /// other agent looking at"). Surfaced as the descriptor's
    /// `recently_touched_files`. Cleared on [`Self::forget_session`].
    session_files: Arc<DashMap<String, Vec<TouchedFile>>>,
    /// `nergal_session_id → last assistant message` (CC's
    /// `last_assistant_message` from the Stop payload). Surfaced verbatim as the
    /// descriptor's `last_assistant_message` — NOT the `summary` field, which
    /// stays reserved for the phase-6 AI recap. Cleared on
    /// [`Self::forget_session`].
    session_last_message: Arc<DashMap<String, String>>,
    /// `nergal_session_id → permission_mode` of the last hook payload that carried one. It
    /// is as old as that hook: a Shift+Tab switch shows at the next event.
    permission_modes: Arc<DashMap<String, String>>,
    /// `nergal_session_id → pty id` of the PTY currently backing the session.
    /// Written only by the PTY lifecycle; the pty id lets a stale teardown
    /// (older PTY) avoid clearing a newer PTY's entry.
    live_ptys: Arc<DashMap<String, LivePty>>,
    pub launch_renames: Arc<DashMap<String, super::codex::launch_rename::LaunchRename>>,
    /// `nergal_session_id → root status` reported over OSC 7501. Kept apart from
    /// `session_activity`: writing the status there would reset the `just_idled`
    /// window and invent a hook mode.
    program_status: Arc<DashMap<String, OwnedStatus>>,
    /// `nergal_session_id → pty id` that has answered an OSC 7501 query, i.e. whose Claude Code
    /// has the protocol on. The agent PTY is an interactive shell, so reports printed by plain
    /// data (`cat`, `curl`) before or after Claude Code must not become the root status.
    program_status_armed: Arc<DashMap<String, String>>,
    codex_hook_status: Arc<Mutex<Option<super::codex::hook_trust::HookStatus>>>,
    codex_thread_state: Arc<DashMap<String, super::codex::thread_watch::ThreadState>>,
    /// Separate from the state map so it survives state removal: a probe that started before a
    /// reset or a PTY teardown must never store its result afterwards.
    codex_thread_epoch: Arc<DashMap<String, u64>>,
    codex_thread_runners: Arc<DashMap<String, Arc<super::codex::hook_trust::ProbeRunner>>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TurnOwner {
    Group(i32),
    Completed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnerIdentity {
    pub leader_start: Option<u64>,
    pub agent_pids: Vec<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TurnStream {
    Hooks,
    RootStatus,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum OwnerKey {
    Group { leader: i32, start: Option<u64> },
    Completed,
    NoOwner,
}

#[derive(Debug, Clone)]
struct LivePty {
    pty_id: String,
    shell_pid: Option<u32>,
    turn_owner: Option<TurnOwner>,
    owner_identity: Option<OwnerIdentity>,
    notes: Vec<(usize, Vec<String>)>,
    turns_started: usize,
    reserved_turn: usize,
    wake_hold: Option<WakeHold>,
}

/// Closes the window between a wake's submit and the turn-start hook, during which the agent
/// still reads as idle.
#[derive(Debug, Clone)]
struct WakeHold {
    owner: OwnerKey,
    turns_at_paste: usize,
    deadline: std::time::Instant,
}

impl LivePty {
    fn owner_key(&self) -> OwnerKey {
        match &self.turn_owner {
            None => OwnerKey::NoOwner,
            Some(TurnOwner::Completed) => OwnerKey::Completed,
            Some(TurnOwner::Group(leader)) => OwnerKey::Group {
                leader: *leader,
                start: self.owner_identity.as_ref().and_then(|i| i.leader_start),
            },
        }
    }

    fn release_notes(&mut self) -> Vec<String> {
        self.turns_started = 0;
        self.reserved_turn = 0;
        self.wake_hold = None;
        std::mem::take(&mut self.notes)
            .into_iter()
            .flat_map(|(_, ids)| ids)
            .collect()
    }
}

struct LivePtyProbe {
    live_ptys: Arc<DashMap<String, LivePty>>,
}

impl SessionProbe for LivePtyProbe {
    fn is_live(&self, session: &str) -> bool {
        self.live_ptys.contains_key(session)
    }

    #[cfg(target_os = "linux")]
    fn held_files(&self, session: &str) -> crate::platform_proc::HeldFiles {
        use crate::platform_proc::{HeldFiles, descendants, held_files};
        let Some(root) = self.live_ptys.get(session).and_then(|l| l.shell_pid) else {
            return HeldFiles::Unavailable;
        };
        let mut pids = vec![root];
        pids.extend(descendants(root));
        held_files(&pids)
    }

    #[cfg(not(target_os = "linux"))]
    fn held_files(&self, _session: &str) -> crate::platform_proc::HeldFiles {
        crate::platform_proc::HeldFiles::Unsupported
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallerError {
    Unidentified,
}

impl AgentRuntimeState {
    /// Build a fresh runtime state with the default set of adapters
    /// registered. The CC adapter ships in the foundation; OpenCode, Pi and
    /// Codex append themselves in their respective changes.
    pub fn bootstrap() -> Result<Self, super::AdapterError> {
        let registry = Arc::new(AgentRegistry::new());
        let claude_code = Arc::new(ClaudeCodeAdapter::new());
        registry.register(claude_code.clone())?;
        super::registry::register_supplementary_adapters(&registry)?;
        let (tx, rx) = unbounded_channel();
        let live_ptys = Arc::new(DashMap::new());
        let probe: Arc<dyn SessionProbe> = Arc::new(LivePtyProbe {
            live_ptys: live_ptys.clone(),
        });
        for adapter in registry.list() {
            adapter.install_session_probe(probe.clone());
        }
        Ok(Self {
            registry,
            agent_id_cache: Arc::new(DashMap::new()),
            claude_code,
            event_sink: tx,
            event_receiver: Arc::new(Mutex::new(Some(rx))),
            cc_session_map: Arc::new(DashMap::new()),
            session_background: Arc::new(DashMap::new()),
            session_activity: Arc::new(DashMap::new()),
            session_files: Arc::new(DashMap::new()),
            session_last_message: Arc::new(DashMap::new()),
            permission_modes: Arc::new(DashMap::new()),
            live_ptys,
            launch_renames: Arc::new(DashMap::new()),
            program_status: Arc::new(DashMap::new()),
            program_status_armed: Arc::new(DashMap::new()),
            codex_hook_status: Arc::new(Mutex::new(None)),
            codex_thread_state: Arc::new(DashMap::new()),
            codex_thread_epoch: Arc::new(DashMap::new()),
            codex_thread_runners: Arc::new(DashMap::new()),
        })
    }

    /// Take the receiver. Called once during app setup; subsequent calls
    /// return `None`. The consumer task owns the receiver from then on.
    pub fn take_event_receiver(&self) -> Option<UnboundedReceiver<HookEvent>> {
        self.event_receiver.lock().take()
    }

    /// Record the agent that owns a session. Call this **before** the PTY
    /// spawn so the SessionStart hook always finds the entry.
    pub fn register_session(&self, nergal_session_id: &str, agent_id: AgentId) {
        self.agent_id_cache
            .insert(nergal_session_id.to_string(), agent_id);
    }

    /// Drop the cache entry for a session. Idempotent. Also tears down any
    /// `claude_code_session_id → nergal_session_id` side-map entries pointing
    /// at this session so MCP identity can't resolve a dead session.
    /// Returns whether a live terminal entry was removed, so callers emit
    /// `session:liveness` only when the live set really changed.
    pub fn forget_session(&self, nergal_session_id: &str) -> bool {
        self.agent_id_cache.remove(nergal_session_id);
        self.cc_session_map
            .retain(|_cc, csid| csid != nergal_session_id);
        self.session_background.remove(nergal_session_id);
        self.session_activity.remove(nergal_session_id);
        self.session_files.remove(nergal_session_id);
        self.session_last_message.remove(nergal_session_id);
        self.permission_modes.remove(nergal_session_id);
        let was_live = self.live_ptys.remove(nergal_session_id).is_some();
        self.launch_renames.remove(nergal_session_id);
        self.program_status.remove(nergal_session_id);
        self.program_status_armed.remove(nergal_session_id);
        self.codex_thread_state.remove(nergal_session_id);
        self.codex_thread_runners.remove(nergal_session_id);
        was_live
    }

    /// Overwrites any prior pty id: the newest reservation owns the entry.
    /// Returns whether the live set changed, so callers emit `session:liveness`
    /// only on a real transition.
    pub fn mark_live(&self, session_id: &str, pty_id: &str) -> bool {
        self.live_ptys
            .insert(
                session_id.to_string(),
                LivePty {
                    pty_id: pty_id.to_string(),
                    shell_pid: None,
                    turn_owner: None,
                    owner_identity: None,
                    notes: Vec::new(),
                    turns_started: 0,
                    reserved_turn: 0,
                    wake_hold: None,
                },
            )
            .is_none()
    }

    /// Replaces any older entry: a relaunch or a blocked manual rename re-arms.
    pub fn arm_launch_rename(&self, session_id: &str, pty_id: &str) {
        self.launch_renames.insert(
            session_id.to_string(),
            super::codex::launch_rename::LaunchRename::arm(pty_id),
        );
    }

    pub fn disarm_launch_rename(&self, session_id: &str) {
        self.launch_renames.remove(session_id);
    }

    pub fn pending_rename_nonce(&self, session_id: &str) -> Option<u64> {
        self.launch_renames.get(session_id).map(|e| e.nonce)
    }

    pub fn disarm_pending_rename_if(&self, session_id: &str, nonce: u64) {
        self.launch_renames
            .remove_if(session_id, |_, entry| entry.nonce == nonce);
    }

    pub fn note_launch_stop(&self, session_id: &str) {
        let live = self.live_pty(session_id);
        if let Some(mut entry) = self.launch_renames.get_mut(session_id) {
            entry.note_stop(live.as_deref());
        }
    }

    pub fn launch_rename_eligible(&self, session_id: &str) -> bool {
        let live = self.live_pty(session_id);
        self.launch_renames
            .get(session_id)
            .is_some_and(|entry| entry.eligible(live.as_deref()))
    }

    pub fn live_pty(&self, session_id: &str) -> Option<String> {
        self.live_ptys.get(session_id).map(|p| p.pty_id.clone())
    }

    /// Registers the PTY's shell pid only while `pty_id` is still the
    /// session's PTY.
    pub fn set_shell_pid(&self, session_id: &str, pty_id: &str, pid: u32) {
        if let Some(mut live) = self.live_ptys.get_mut(session_id)
            && live.pty_id == pty_id
        {
            live.shell_pid = Some(pid);
        }
    }

    /// Returns the ids noted under the owner this replaces, plus any noted while there was none.
    pub fn record_turn_owner(
        &self,
        session_id: &str,
        pty_id: &str,
        owner: TurnOwner,
    ) -> Vec<String> {
        let Some(mut live) = self.live_ptys.get_mut(session_id) else {
            return Vec::new();
        };
        if live.pty_id != pty_id {
            return Vec::new();
        }
        let mut released = Vec::new();
        if live.turn_owner.as_ref() != Some(&owner) {
            live.owner_identity = None;
            released = live.release_notes();
        }
        live.turn_owner = Some(owner);
        released
    }

    pub fn record_owner_identity(
        &self,
        session_id: &str,
        pty_id: &str,
        identity: OwnerIdentity,
    ) -> Vec<String> {
        let Some(mut live) = self.live_ptys.get_mut(session_id) else {
            return Vec::new();
        };
        if live.pty_id != pty_id {
            return Vec::new();
        }
        let mut released = Vec::new();
        live.owner_identity = Some(match live.owner_identity.take() {
            Some(mut current) if current.leader_start == identity.leader_start => {
                for pid in identity.agent_pids {
                    if !current.agent_pids.contains(&pid) {
                        current.agent_pids.push(pid);
                    }
                }
                current
            }
            Some(_) => {
                released = live.release_notes();
                identity
            }
            None => identity,
        });
        released
    }

    pub fn owner_key(&self, session_id: &str) -> OwnerKey {
        self.live_ptys
            .get(session_id)
            .map_or(OwnerKey::NoOwner, |l| l.owner_key())
    }

    /// The turn stream the session's own agent drives: ends from the other stream arrive out of
    /// order against the next start, so they must not count.
    pub fn turn_stream(&self, session_id: &str) -> TurnStream {
        if self.resolve(session_id) == Some(AgentId::codex()) {
            TurnStream::RootStatus
        } else {
            TurnStream::Hooks
        }
    }

    pub fn begin_turn(&self, session_id: &str, owner: &OwnerKey, stream: TurnStream) {
        if *owner == OwnerKey::NoOwner || stream != self.turn_stream(session_id) {
            return;
        }
        if let Some(mut live) = self.live_ptys.get_mut(session_id)
            && live.owner_key() == *owner
        {
            live.turns_started += 1;
            live.wake_hold = None;
        }
    }

    /// Clears the notes whose processing turn is the one that just ended or an earlier one.
    pub fn end_turn(&self, session_id: &str, owner: &OwnerKey, stream: TurnStream) {
        if *owner == OwnerKey::NoOwner || stream != self.turn_stream(session_id) {
            return;
        }
        if let Some(mut live) = self.live_ptys.get_mut(session_id)
            && live.owner_key() == *owner
        {
            let ended = live.turns_started;
            live.notes.retain(|(clear_after, _)| *clear_after > ended);
        }
    }

    pub fn current_turn(&self, session_id: &str, owner: &OwnerKey) -> usize {
        self.live_ptys
            .get(session_id)
            .filter(|live| live.owner_key() == *owner)
            .map_or(0, |live| live.turns_started)
    }

    pub fn set_permission_mode(&self, session_id: &str, mode: &str) {
        self.permission_modes
            .insert(session_id.to_string(), mode.to_string());
    }

    pub fn permission_mode(&self, session_id: &str) -> Option<String> {
        self.permission_modes
            .get(session_id)
            .map(|mode| mode.clone())
    }

    /// A hold for an owner that is no longer the current one is ignored: that owner's turn
    /// accounting is gone, so nothing could end the hold except its deadline.
    pub fn hold_wake_at(
        &self,
        session_id: &str,
        owner: &OwnerKey,
        now: std::time::Instant,
        ttl: std::time::Duration,
    ) {
        let Some(mut live) = self.live_ptys.get_mut(session_id) else {
            return;
        };
        if live.owner_key() != *owner {
            return;
        }
        live.wake_hold = Some(WakeHold {
            owner: owner.clone(),
            turns_at_paste: live.turns_started,
            deadline: now + ttl,
        });
    }

    pub fn wake_held_at(&self, session_id: &str, now: std::time::Instant) -> bool {
        self.live_ptys.get(session_id).is_some_and(|live| {
            live.wake_hold.as_ref().is_some_and(|hold| {
                live.owner_key() == hold.owner
                    && live.turns_started <= hold.turns_at_paste
                    && now < hold.deadline
            })
        })
    }

    pub fn reserve_wake_turn(&self, session_id: &str, owner: &OwnerKey) -> usize {
        let Some(mut live) = self.live_ptys.get_mut(session_id) else {
            return 1;
        };
        if live.owner_key() != *owner {
            return 1;
        }
        live.reserved_turn = live.reserved_turn.max(live.turns_started) + 1;
        live.reserved_turn
    }

    pub fn release_wake_turn(&self, session_id: &str, owner: &OwnerKey, turn: usize) {
        if let Some(mut live) = self.live_ptys.get_mut(session_id)
            && live.owner_key() == *owner
            && live.reserved_turn == turn
        {
            live.reserved_turn = turn.saturating_sub(1);
        }
    }

    /// Notes only while `owner` is still the current owner, so a wake decided for an owner that
    /// has since ended is refused and its caller requeues at once. `clear_after` is the turn
    /// that processes the ids; a no-owner note is released by an owner change or the PTY end.
    pub fn note_consumed_at(
        &self,
        session_id: &str,
        owner: &OwnerKey,
        ids: &[String],
        clear_after: usize,
    ) -> bool {
        let Some(mut live) = self.live_ptys.get_mut(session_id) else {
            return false;
        };
        if live.owner_key() != *owner {
            return false;
        }
        live.notes.push((clear_after, ids.to_vec()));
        true
    }

    pub fn note_consumed(&self, session_id: &str, owner: &OwnerKey, ids: &[String]) -> bool {
        let turn = self.current_turn(session_id, owner);
        self.note_consumed_at(session_id, owner, ids, turn)
    }

    /// A late SessionEnd of a previous process has no ancestor in common with the current
    /// owner, so it must change nothing.
    pub fn end_owner(&self, session_id: &str, sender_ancestors: &[u32]) -> Vec<String> {
        let Some(mut live) = self.live_ptys.get_mut(session_id) else {
            return Vec::new();
        };
        let Some(TurnOwner::Group(leader)) = live.turn_owner else {
            return Vec::new();
        };
        if !u32::try_from(leader).is_ok_and(|l| sender_ancestors.contains(&l)) {
            return Vec::new();
        }
        live.turn_owner = None;
        live.owner_identity = None;
        live.release_notes()
    }

    #[cfg(target_os = "linux")]
    pub fn stale_owner_notes(&self) -> Vec<(String, Vec<String>)> {
        let mut out = Vec::new();
        for mut entry in self.live_ptys.iter_mut() {
            let OwnerKey::Group {
                leader,
                start: Some(start),
            } = entry.owner_key()
            else {
                continue;
            };
            let current = u32::try_from(leader)
                .ok()
                .and_then(crate::platform_proc::start_time_of);
            if current == Some(start) {
                continue;
            }
            entry.turn_owner = None;
            entry.owner_identity = None;
            let released = entry.release_notes();
            if !released.is_empty() {
                out.push((entry.key().clone(), released));
            }
        }
        out
    }

    #[cfg(not(target_os = "linux"))]
    pub fn stale_owner_notes(&self) -> Vec<(String, Vec<String>)> {
        Vec::new()
    }

    /// `None` means the pty did not own the entry, which is how the EOF path
    /// learns whether the live set changed without a racy pre-read.
    pub fn mark_dead_if_notes(&self, session_id: &str, pty_id: &str) -> Option<Vec<String>> {
        self.remove_live_if(session_id, pty_id)
            .map(|mut live| live.release_notes())
    }

    pub fn owner_identity(&self, session_id: &str) -> Option<OwnerIdentity> {
        self.live_ptys
            .get(session_id)
            .and_then(|l| l.owner_identity.clone())
    }

    /// The agent exited: its terminal now belongs to the shell, so no turn owner remains.
    #[cfg_attr(target_os = "linux", allow(dead_code))]
    pub fn clear_turn_owner(&self, session_id: &str) -> Vec<String> {
        let Some(mut live) = self.live_ptys.get_mut(session_id) else {
            return Vec::new();
        };
        live.turn_owner = None;
        live.owner_identity = None;
        live.release_notes()
    }

    pub fn turn_owner(&self, session_id: &str) -> Option<TurnOwner> {
        self.live_ptys
            .get(session_id)
            .and_then(|l| l.turn_owner.clone())
    }

    pub fn codex_hook_status(&self) -> Option<super::codex::hook_trust::HookStatus> {
        *self.codex_hook_status.lock()
    }

    pub fn set_codex_hook_status(&self, status: super::codex::hook_trust::HookStatus) {
        *self.codex_hook_status.lock() = Some(status);
    }

    pub fn resume_traits_for(&self, agent_id: &str) -> ResumeTraits {
        AgentId::new(agent_id)
            .ok()
            .and_then(|id| self.registry.get(&id))
            .map(|a| a.resume_traits())
            .unwrap_or_default()
    }

    pub fn shell_pid(&self, session_id: &str) -> Option<u32> {
        self.live_ptys.get(session_id).and_then(|l| l.shell_pid)
    }

    /// The live session a caller runs in: the nearest ancestor that is a live
    /// session's shell. A present hint must resolve to that same session.
    pub fn resolve_caller(
        &self,
        hint: Option<&str>,
        ancestors: &[u32],
    ) -> Result<String, CallerError> {
        let bound = self
            .ancestor_session(ancestors)
            .ok_or(CallerError::Unidentified)?;
        match hint {
            None => Ok(bound),
            Some(h) if self.resolve_session_hint(h).as_deref() == Some(bound.as_str()) => Ok(bound),
            Some(_) => Err(CallerError::Unidentified),
        }
    }

    pub fn shell_pids(&self) -> Vec<u32> {
        self.live_ptys.iter().filter_map(|e| e.shell_pid).collect()
    }

    /// The live session whose PTY shell is the nearest ancestor, ignoring any hint.
    pub fn ancestor_session(&self, ancestors: &[u32]) -> Option<String> {
        ancestors.iter().find_map(|pid| {
            self.live_ptys
                .iter()
                .find(|e| e.shell_pid == Some(*pid))
                .map(|e| e.key().clone())
        })
    }

    pub fn mark_dead(&self, session_id: &str) -> bool {
        let was_live = self.live_ptys.remove(session_id).is_some();
        self.bump_codex_thread_epoch(session_id);
        self.codex_thread_state.remove(session_id);
        was_live
    }

    /// Clear liveness only if `pty_id` is still the session's PTY, so a late
    /// teardown of an old PTY cannot kill a newer one's entry.
    pub fn mark_dead_if(&self, session_id: &str, pty_id: &str) -> bool {
        self.remove_live_if(session_id, pty_id).is_some()
    }

    fn remove_live_if(&self, session_id: &str, pty_id: &str) -> Option<LivePty> {
        let (_, removed) = self
            .live_ptys
            .remove_if(session_id, |_, current| current.pty_id == pty_id)?;
        self.bump_codex_thread_epoch(session_id);
        self.codex_thread_state.remove(session_id);
        Some(removed)
    }

    fn bump_codex_thread_epoch(&self, session_id: &str) {
        *self
            .codex_thread_epoch
            .entry(session_id.to_string())
            .or_insert(0) += 1;
    }

    pub fn codex_thread_epoch(&self, session_id: &str) -> u64 {
        self.codex_thread_epoch
            .get(session_id)
            .map_or(0, |epoch| *epoch)
    }

    /// Always moves the epoch, even when the state was already `Ok`, so a probe in flight cannot
    /// store a stale result after the reset.
    pub fn reset_codex_thread_state(&self, session_id: &str) -> bool {
        let mut epoch = self
            .codex_thread_epoch
            .entry(session_id.to_string())
            .or_insert(0);
        *epoch += 1;
        self.codex_thread_state
            .insert(
                session_id.to_string(),
                super::codex::thread_watch::ThreadState::Ok,
            )
            .is_none_or(|previous| previous != super::codex::thread_watch::ThreadState::Ok)
    }

    /// The epoch entry stays locked while the state is written, so a concurrent reset cannot
    /// slip between the comparison and the store.
    pub fn set_codex_thread_state_at(
        &self,
        session_id: &str,
        epoch: u64,
        state: super::codex::thread_watch::ThreadState,
    ) -> bool {
        let current = self
            .codex_thread_epoch
            .entry(session_id.to_string())
            .or_insert(0);
        if *current != epoch {
            return false;
        }
        self.codex_thread_state
            .insert(session_id.to_string(), state)
            .is_none_or(|previous| previous != state)
    }

    /// True when the state differs from the stored one or none was stored, so the first result
    /// after a relaunch always reaches the frontend.
    pub fn set_codex_thread_state(
        &self,
        session_id: &str,
        state: super::codex::thread_watch::ThreadState,
    ) -> bool {
        self.codex_thread_state
            .insert(session_id.to_string(), state)
            .is_none_or(|previous| previous != state)
    }

    pub fn codex_thread_runner(
        &self,
        session_id: &str,
        make: impl FnOnce() -> Arc<super::codex::hook_trust::ProbeRunner>,
    ) -> Arc<super::codex::hook_trust::ProbeRunner> {
        self.codex_thread_runners
            .entry(session_id.to_string())
            .or_insert_with(make)
            .clone()
    }

    pub fn apply_program_status(
        &self,
        session_id: &str,
        pty_id: &str,
        action: ReportAction,
        now: u64,
    ) -> Option<StatusChange> {
        let live = self
            .live_ptys
            .get(session_id)
            .is_some_and(|p| p.pty_id == pty_id);
        if !live {
            return None;
        }
        match action {
            ReportAction::Ignore => None,
            ReportAction::Clear => {
                let (_, removed) = self.program_status.remove(session_id)?;
                Some(StatusChange {
                    previous: Some(removed.status),
                    current: None,
                })
            }
            ReportAction::Set(status) => match self.program_status.entry(session_id.to_string()) {
                Entry::Occupied(mut occupied) => {
                    let entry = occupied.get_mut();
                    entry.pty_id = pty_id.to_string();
                    if entry.status == status {
                        return None;
                    }
                    let previous = std::mem::replace(&mut entry.status, status.clone());
                    entry.set_at = now;
                    Some(StatusChange {
                        previous: Some(previous),
                        current: Some(status),
                    })
                }
                Entry::Vacant(vacant) => {
                    vacant.insert(OwnedStatus {
                        pty_id: pty_id.to_string(),
                        status: status.clone(),
                        set_at: now,
                    });
                    Some(StatusChange {
                        previous: None,
                        current: Some(status),
                    })
                }
            },
        }
    }

    /// A newer PTY's arming replaces the older one's, so the old shell stops being believed.
    pub fn arm_program_status(&self, session_id: &str, pty_id: &str) {
        let live = self
            .live_ptys
            .get(session_id)
            .is_some_and(|p| p.pty_id == pty_id);
        if !live {
            return;
        }
        self.program_status_armed
            .insert(session_id.to_string(), pty_id.to_string());
    }

    pub fn disarm_program_status(&self, session_id: &str) {
        self.program_status_armed.remove(session_id);
    }

    pub fn program_status_armed(&self, session_id: &str, pty_id: &str) -> bool {
        self.program_status_armed
            .get(session_id)
            .is_some_and(|armed| *armed == pty_id)
    }

    pub fn clear_program_status_if(&self, session_id: &str, pty_id: &str) -> Option<StatusChange> {
        self.program_status_armed
            .remove_if(session_id, |_, armed| armed == pty_id);
        let (_, removed) = self
            .program_status
            .remove_if(session_id, |_, owned| owned.pty_id == pty_id)?;
        Some(StatusChange {
            previous: Some(removed.status),
            current: None,
        })
    }

    pub fn program_status(&self, session_id: &str) -> Option<OwnedStatus> {
        self.program_status.get(session_id).map(|e| e.clone())
    }

    pub fn is_live(&self, session_id: &str) -> bool {
        self.live_ptys.contains_key(session_id)
    }

    /// Snapshot of the live session id set: sessions with a live PTY (`live_ptys`),
    /// independent of `agent_id_cache`. Owned, lock-free per entry.
    pub fn live_session_ids(&self) -> std::collections::HashSet<String> {
        self.live_ptys.iter().map(|e| e.key().clone()).collect()
    }

    /// Resolve an agent id to its verified headless print command (for the
    /// opt-in summarizer). `None` when the id is unregistered or the adapter
    /// has no verified non-interactive print mode.
    pub fn headless_print_command(&self, agent_id: &str) -> Option<super::HeadlessPrintCommand> {
        let id = AgentId::new(agent_id).ok()?;
        self.registry.get(&id)?.headless_print_command()
    }

    /// Record background tasks + crons captured from a `Stop`/`SubagentStop`
    /// payload for a session (overwrites the previous snapshot).
    pub fn set_session_background(
        &self,
        nergal_session_id: &str,
        background_tasks: Vec<serde_json::Value>,
        session_crons: Vec<serde_json::Value>,
    ) {
        self.session_background.insert(
            nergal_session_id.to_string(),
            (background_tasks, session_crons),
        );
    }

    /// `(background_tasks, session_crons)` for a session; empty when none seen.
    pub fn session_background(&self, nergal_session_id: &str) -> SessionBackground {
        self.session_background
            .get(nergal_session_id)
            .map(|r| r.clone())
            .unwrap_or_default()
    }

    /// Record live activity for a session: set its mode (`running` | `idle` |
    /// `needs_attention`), the optional `waiting_for` reason, and stamp the
    /// moment. Called by the hook dispatcher for every agent-meaningful event
    /// so the MCP descriptor reflects work as it happens rather than the frozen
    /// DB row.
    pub fn record_activity(&self, nergal_session_id: &str, mode: &str, waiting_for: Option<&str>) {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        self.session_activity.insert(
            nergal_session_id.to_string(),
            SessionActivity {
                mode: mode.to_string(),
                last_activity: now,
                waiting_for: waiting_for.map(str::to_string),
            },
        );
    }

    /// Live activity snapshot for a session, or `None` when no event has been
    /// recorded since the daemon started (the descriptor then falls back to the
    /// persisted DB row).
    pub fn session_activity(&self, nergal_session_id: &str) -> Option<SessionActivity> {
        self.session_activity
            .get(nergal_session_id)
            .map(|r| r.clone())
    }

    /// Upper bound on a session's remembered touched files.
    const RECENT_FILES_CAP: usize = 15;

    /// Record a file a session just touched, with the tool that touched it
    /// (read or wrote). Moves an existing path to the front (most-recent-first,
    /// refreshing its tool) and caps the list.
    pub fn record_touched_file(&self, nergal_session_id: &str, path: &str, tool: &str) {
        let mut entry = self
            .session_files
            .entry(nergal_session_id.to_string())
            .or_default();
        entry.retain(|f| f.path != path);
        entry.insert(
            0,
            TouchedFile {
                path: path.to_string(),
                tool: tool.to_string(),
            },
        );
        entry.truncate(Self::RECENT_FILES_CAP);
    }

    /// Recently touched files for a session, most-recent-first; empty when none.
    pub fn session_files(&self, nergal_session_id: &str) -> Vec<TouchedFile> {
        self.session_files
            .get(nergal_session_id)
            .map(|r| r.clone())
            .unwrap_or_default()
    }

    /// Record (or clear) a session's last assistant message. An empty/absent
    /// message clears any prior value so a stale line can't linger.
    pub fn set_session_last_message(&self, nergal_session_id: &str, message: Option<String>) {
        match message.filter(|s| !s.trim().is_empty()) {
            Some(s) => {
                self.session_last_message
                    .insert(nergal_session_id.to_string(), s);
            }
            None => {
                self.session_last_message.remove(nergal_session_id);
            }
        }
    }

    /// A session's last assistant message, or `None` when none captured.
    pub fn session_last_message(&self, nergal_session_id: &str) -> Option<String> {
        self.session_last_message
            .get(nergal_session_id)
            .map(|r| r.clone())
    }

    /// Record a `claude_code_session_id → nergal_session_id` mapping for MCP
    /// identity resolution. No-op overwrite if already present.
    pub fn map_cc_session(&self, cc_session_id: &str, nergal_session_id: &str) {
        self.cc_session_map
            .insert(cc_session_id.to_string(), nergal_session_id.to_string());
    }

    /// Resolve an MCP-reported env hint to a session with a live PTY (the
    /// `live_ptys` set, not the adapter cache). Tries the hint as a nergal id
    /// (the inherited `NERGAL_SESSION_ID` path), then the CC side map. Returns
    /// `None` for an unknown or not-live id, so a killed session that still has
    /// an adapter cache entry is unidentified.
    pub fn resolve_session_hint(&self, hint: &str) -> Option<String> {
        if self.live_ptys.contains_key(hint) {
            return Some(hint.to_string());
        }
        self.cc_session_map
            .get(hint)
            .map(|r| r.clone())
            .filter(|id| self.live_ptys.contains_key(id))
    }

    /// Resolve a session to its agent id. Cache-only — the DB-fallback path
    /// belongs to the dispatcher (which has access to `SharedDb`); putting it
    /// here would muddy the separation between agent state and DB state.
    pub fn resolve(&self, nergal_session_id: &str) -> Option<AgentId> {
        self.agent_id_cache
            .get(nergal_session_id)
            .map(|r| r.clone())
    }
}

#[cfg(test)]
#[path = "caller_identity_tests.rs"]
mod caller_identity_tests;

#[cfg(test)]
#[path = "turn_owner_tests.rs"]
mod turn_owner_tests;

#[cfg(test)]
#[path = "liveness_tests.rs"]
mod liveness_tests;

#[cfg(test)]
#[path = "liveness_changed_tests.rs"]
mod liveness_changed_tests;

#[cfg(test)]
#[path = "liveness_review_tests.rs"]
mod liveness_review_tests;

#[cfg(test)]
#[path = "identity_liveness_tests.rs"]
mod identity_liveness_tests;

#[cfg(test)]
#[path = "program_status_state_tests.rs"]
mod program_status_state_tests;

#[cfg(test)]
#[path = "program_status_arming_tests.rs"]
mod program_status_arming_tests;

#[cfg(test)]
#[path = "program_status_rereview_tests.rs"]
mod program_status_rereview_tests;

#[cfg(test)]
#[path = "state_thread_state_tests.rs"]
mod state_thread_state_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bootstrap_registers_claude_code_adapter() {
        let state = AgentRuntimeState::bootstrap().unwrap();
        assert!(state.registry.get(&AgentId::claude_code()).is_some());
    }

    #[test]
    fn register_then_resolve_round_trips() {
        let state = AgentRuntimeState::bootstrap().unwrap();
        state.register_session("session-1", AgentId::claude_code());
        assert_eq!(state.resolve("session-1"), Some(AgentId::claude_code()));
    }

    #[test]
    fn forget_removes_cache_entry() {
        let state = AgentRuntimeState::bootstrap().unwrap();
        state.register_session("s", AgentId::claude_code());
        state.forget_session("s");
        assert!(state.resolve("s").is_none());
    }

    #[test]
    fn unknown_session_resolves_to_none() {
        let state = AgentRuntimeState::bootstrap().unwrap();
        assert!(state.resolve("never-registered").is_none());
    }

    #[test]
    fn hint_resolves_registered_nergal_id() {
        let state = AgentRuntimeState::bootstrap().unwrap();
        state.register_session("clui-1", AgentId::claude_code());
        state.mark_live("clui-1", "pty-test");
        assert_eq!(
            state.resolve_session_hint("clui-1").as_deref(),
            Some("clui-1")
        );
    }

    #[test]
    fn unknown_hint_is_unidentified() {
        let state = AgentRuntimeState::bootstrap().unwrap();
        assert!(state.resolve_session_hint("nope").is_none());
    }

    #[test]
    fn cc_side_map_resolves_to_nergal_id() {
        let state = AgentRuntimeState::bootstrap().unwrap();
        state.register_session("clui-1", AgentId::claude_code());
        state.mark_live("clui-1", "pty-test");
        state.map_cc_session("cc-abc", "clui-1");
        assert_eq!(
            state.resolve_session_hint("cc-abc").as_deref(),
            Some("clui-1")
        );
    }

    #[test]
    fn forget_tears_down_cc_side_map() {
        let state = AgentRuntimeState::bootstrap().unwrap();
        state.register_session("clui-1", AgentId::claude_code());
        state.mark_live("clui-1", "pty-test");
        state.map_cc_session("cc-abc", "clui-1");
        state.forget_session("clui-1");
        assert!(state.resolve_session_hint("cc-abc").is_none());
    }

    #[test]
    fn activity_is_absent_until_recorded_then_reflects_latest() {
        let state = AgentRuntimeState::bootstrap().unwrap();
        assert!(state.session_activity("s").is_none());
        state.record_activity("s", "running", None);
        let a = state.session_activity("s").unwrap();
        assert_eq!(a.mode, "running");
        assert!(a.waiting_for.is_none());
        state.record_activity("s", "needs_attention", Some("permission prompt"));
        let a = state.session_activity("s").unwrap();
        assert_eq!(a.mode, "needs_attention");
        assert_eq!(a.waiting_for.as_deref(), Some("permission prompt"));
        // A later non-attention event clears the reason.
        state.record_activity("s", "idle", None);
        assert!(state.session_activity("s").unwrap().waiting_for.is_none());
    }

    #[test]
    fn forget_clears_activity() {
        let state = AgentRuntimeState::bootstrap().unwrap();
        state.record_activity("s", "running", None);
        state.forget_session("s");
        assert!(state.session_activity("s").is_none());
    }

    #[test]
    fn touched_files_are_most_recent_first_and_deduped_with_tool() {
        let state = AgentRuntimeState::bootstrap().unwrap();
        state.record_touched_file("s", "a.rs", "Read");
        state.record_touched_file("s", "b.rs", "Read");
        state.record_touched_file("s", "a.rs", "Edit"); // re-touch moves to front + refreshes tool
        let files = state.session_files("s");
        let pairs: Vec<(&str, &str)> = files
            .iter()
            .map(|f| (f.path.as_str(), f.tool.as_str()))
            .collect();
        assert_eq!(pairs, vec![("a.rs", "Edit"), ("b.rs", "Read")]);
    }

    #[test]
    fn touched_files_are_capped() {
        let state = AgentRuntimeState::bootstrap().unwrap();
        for i in 0..30 {
            state.record_touched_file("s", &format!("f{i}.rs"), "Read");
        }
        let files = state.session_files("s");
        assert_eq!(files.len(), AgentRuntimeState::RECENT_FILES_CAP);
        assert_eq!(files[0].path, "f29.rs"); // newest first
    }

    #[test]
    fn forget_clears_touched_files() {
        let state = AgentRuntimeState::bootstrap().unwrap();
        state.record_touched_file("s", "a.rs", "Read");
        state.forget_session("s");
        assert!(state.session_files("s").is_empty());
    }

    #[test]
    fn last_message_sets_and_empty_clears() {
        let state = AgentRuntimeState::bootstrap().unwrap();
        assert!(state.session_last_message("s").is_none());
        state.set_session_last_message("s", Some("did the thing".into()));
        assert_eq!(
            state.session_last_message("s").as_deref(),
            Some("did the thing")
        );
        // A blank/None message clears the stale value.
        state.set_session_last_message("s", Some("   ".into()));
        assert!(state.session_last_message("s").is_none());
    }
}

#[cfg(test)]
#[path = "owner_identity_tests.rs"]
mod owner_identity_tests;

#[cfg(test)]
#[path = "state_probe_tests.rs"]
mod state_probe_tests;

#[cfg(test)]
#[path = "state_hold_tests.rs"]
mod state_hold_tests;

#[cfg(test)]
#[path = "state_permission_mode_tests.rs"]
mod state_permission_mode_tests;
