use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use termwiz::escape::Action;
use termwiz::escape::osc::OperatingSystemCommand;
use wezterm_term::{Alert, AlertHandler};

const TOAST_WINDOW: Duration = Duration::from_secs(2);
const BELL_WINDOW: Duration = Duration::from_secs(1);
const PROGRESS_WINDOW: Duration = Duration::from_millis(100);
const HEARTBEAT: Duration = Duration::from_secs(5);
const OSC99_TTL: Duration = Duration::from_secs(2);
const QUEUE_CAP: usize = 64;
const TITLE_MAX: usize = 80;
const BODY_MAX: usize = 400;
const CONEMU_COMMANDS: std::ops::RangeInclusive<u32> = 1..=12;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProgressState {
    Normal,
    Error,
    Indeterminate,
    Paused,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgressUpdate {
    pub state: Option<ProgressState>,
    pub value: Option<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OutAlert {
    Bell,
    Notify { title: Option<String>, body: String },
    Progress(ProgressUpdate),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlertIdentity {
    pub term_key: String,
    pub owner: Option<String>,
    pub pty_id: String,
}

pub type Clock = Arc<dyn Fn() -> Instant + Send + Sync>;

enum Raw {
    Bell,
    Notify { title: Option<String>, body: String },
}

struct ProgressTrack {
    state: ProgressState,
    value: Option<u8>,
    last_report: Instant,
}

struct PendingOsc99 {
    id: Option<String>,
    title: String,
    body: String,
    since: Instant,
}

#[derive(Default)]
struct Inner {
    identity: Option<AlertIdentity>,
    events: VecDeque<Raw>,
    held_toast: Option<(Option<String>, String)>,
    pending_progress: Option<ProgressUpdate>,
    last_bell: Option<Instant>,
    last_toast: Option<Instant>,
    last_progress: Option<Instant>,
    progress: Option<ProgressTrack>,
    shown: bool,
    pending99: Option<PendingOsc99>,
    closed: bool,
    finished: bool,
}

struct Shared {
    inner: Mutex<Inner>,
    wake: Condvar,
    clock: Clock,
}

struct BellHandler(AlertRelay);

impl AlertHandler for BellHandler {
    fn alert(&mut self, alert: Alert) {
        if matches!(alert, Alert::Bell) {
            self.0.push(Raw::Bell);
        }
    }
}

#[derive(Clone)]
pub struct AlertRelay {
    shared: Arc<Shared>,
}

fn open(last: Option<Instant>, window: Duration, now: Instant) -> bool {
    last.is_none_or(|at| now.saturating_duration_since(at) >= window)
}

fn removal() -> ProgressUpdate {
    ProgressUpdate {
        state: None,
        value: None,
    }
}

fn earliest(a: Option<Instant>, b: Option<Instant>) -> Option<Instant> {
    match (a, b) {
        (Some(x), Some(y)) => Some(x.min(y)),
        (x, None) => x,
        (None, y) => y,
    }
}

fn toast_of(title: &str, body: &str) -> Option<Raw> {
    let title = sanitize(title, TITLE_MAX);
    let body = sanitize(body, BODY_MAX);
    if title.is_empty() && body.is_empty() {
        return None;
    }
    Some(Raw::Notify {
        title: (!title.is_empty()).then_some(title),
        body,
    })
}

fn pass_bell(inner: &mut Inner, now: Instant, out: &mut Vec<OutAlert>) {
    if open(inner.last_bell, BELL_WINDOW, now) {
        inner.last_bell = Some(now);
        out.push(OutAlert::Bell);
    }
}

fn drain_inner(inner: &mut Inner, now: Instant) -> (Vec<OutAlert>, Option<Instant>) {
    let mut out = Vec::new();
    if inner.finished {
        return (out, None);
    }
    if inner.closed {
        if let Some((title, body)) = inner.held_toast.take() {
            out.push(OutAlert::Notify { title, body });
        }
        while let Some(raw) = inner.events.pop_front() {
            match raw {
                Raw::Bell => pass_bell(inner, now, &mut out),
                Raw::Notify { title, body } => out.push(OutAlert::Notify { title, body }),
            }
        }
        inner.pending_progress = None;
        if inner.shown || inner.progress.is_some() {
            out.push(OutAlert::Progress(removal()));
        }
        inner.shown = false;
        inner.finished = true;
        return (out, None);
    }

    if open(inner.last_toast, TOAST_WINDOW, now)
        && let Some((title, body)) = inner.held_toast.take()
    {
        out.push(OutAlert::Notify { title, body });
        inner.last_toast = Some(now);
    }
    while let Some(raw) = inner.events.pop_front() {
        match raw {
            Raw::Bell => pass_bell(inner, now, &mut out),
            Raw::Notify { title, body } => {
                if open(inner.last_toast, TOAST_WINDOW, now) {
                    inner.last_toast = Some(now);
                    out.push(OutAlert::Notify { title, body });
                } else {
                    inner.held_toast = Some((title, body));
                }
            }
        }
    }
    if open(inner.last_progress, PROGRESS_WINDOW, now)
        && let Some(update) = inner.pending_progress.take()
    {
        inner.last_progress = Some(now);
        inner.shown = update.state.is_some();
        out.push(OutAlert::Progress(update));
    }

    let toast_deadline = inner
        .held_toast
        .as_ref()
        .and(inner.last_toast)
        .map(|at| at + TOAST_WINDOW);
    let progress_deadline = inner
        .pending_progress
        .as_ref()
        .and(inner.last_progress)
        .map(|at| at + PROGRESS_WINDOW);
    (out, earliest(toast_deadline, progress_deadline))
}

fn lock(shared: &Shared) -> MutexGuard<'_, Inner> {
    shared
        .inner
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

impl AlertRelay {
    #[cfg(test)]
    pub(crate) fn pending_osc99_chars(&self) -> usize {
        lock(&self.shared)
            .pending99
            .as_ref()
            .map_or(0, |c| c.title.chars().count() + c.body.chars().count())
    }

    pub fn new() -> Self {
        Self::with_clock(Arc::new(Instant::now))
    }

    pub fn with_clock(clock: Clock) -> Self {
        Self {
            shared: Arc::new(Shared {
                inner: Mutex::new(Inner::default()),
                wake: Condvar::new(),
                clock,
            }),
        }
    }

    pub fn bell_handler(&self) -> Box<dyn AlertHandler> {
        Box::new(BellHandler(self.clone()))
    }

    pub fn set_identity(&self, identity: AlertIdentity) {
        lock(&self.shared).identity = Some(identity);
    }

    pub fn identity(&self) -> Option<AlertIdentity> {
        lock(&self.shared).identity.clone()
    }

    fn now(&self) -> Instant {
        (self.shared.clock)()
    }

    fn push(&self, raw: Raw) {
        let mut inner = lock(&self.shared);
        Self::push_locked(&mut inner, raw);
        drop(inner);
        self.shared.wake.notify_all();
    }

    fn push_locked(inner: &mut Inner, raw: Raw) {
        if inner.closed {
            return;
        }
        if inner.events.len() >= QUEUE_CAP {
            inner.events.pop_front();
        }
        inner.events.push_back(raw);
    }

    pub fn observe(&self, action: &Action) {
        let Action::OperatingSystemCommand(command) = action else {
            return;
        };
        match &**command {
            OperatingSystemCommand::SystemNotification(text) => {
                if is_conemu_command(text) {
                    return;
                }
                if let Some(raw) = toast_of("", text) {
                    self.push(raw);
                }
            }
            OperatingSystemCommand::RxvtExtension(params) => {
                if params.first().map(String::as_str) != Some("notify") {
                    return;
                }
                let raw = match params.len() {
                    0 | 1 => None,
                    2 => toast_of("", &params[1]),
                    _ => toast_of(&params[1], &params[2..].join(";")),
                };
                if let Some(raw) = raw {
                    self.push(raw);
                }
            }
            OperatingSystemCommand::Unspecified(params) => {
                match params.first().map(Vec::as_slice) {
                    Some(b"9") => self.observe_osc9(params),
                    Some(b"99") => self.observe_osc99(params),
                    _ => {}
                }
            }
            _ => {}
        }
    }

    fn observe_osc9(&self, params: &[Vec<u8>]) {
        let Some(second) = params.get(1) else {
            return;
        };
        if second.as_slice() == b"4" {
            self.observe_progress(params.get(2), params.get(3));
            return;
        }
        let text = String::from_utf8_lossy(second);
        if is_conemu_command(&text) {
            return;
        }
        let joined = params[1..]
            .iter()
            .map(|p| String::from_utf8_lossy(p))
            .collect::<Vec<_>>()
            .join(";");
        if let Some(raw) = toast_of("", &joined) {
            self.push(raw);
        }
    }

    fn observe_progress(&self, st: Option<&Vec<u8>>, pr: Option<&Vec<u8>>) {
        let Some(st) = st.and_then(|b| std::str::from_utf8(b).ok()?.parse::<u8>().ok()) else {
            return;
        };
        if st > 4 {
            return;
        }
        let percent = match pr {
            None => None,
            Some(bytes) if bytes.is_empty() => None,
            Some(bytes) => {
                let Some(n) = std::str::from_utf8(bytes)
                    .ok()
                    .and_then(|s| s.parse::<u32>().ok())
                else {
                    return;
                };
                Some(n.min(100) as u8)
            }
        };
        let now = self.now();
        let mut inner = lock(&self.shared);
        if inner.closed {
            return;
        }
        if st == 0 {
            if inner.progress.take().is_some() {
                inner.pending_progress = Some(removal());
                drop(inner);
                self.shared.wake.notify_all();
            }
            return;
        }
        let previous = inner.progress.as_ref().and_then(|p| p.value);
        let (state, value) = match st {
            1 => (ProgressState::Normal, Some(percent.unwrap_or(0))),
            2 => (
                ProgressState::Error,
                Some(percent.or(previous).unwrap_or(0)),
            ),
            3 => (ProgressState::Indeterminate, None),
            _ => (
                ProgressState::Paused,
                Some(percent.or(previous).unwrap_or(0)),
            ),
        };
        let unchanged = inner.progress.as_ref().is_some_and(|p| {
            p.state == state
                && p.value == value
                && now.saturating_duration_since(p.last_report) < HEARTBEAT
        });
        if unchanged {
            return;
        }
        inner.progress = Some(ProgressTrack {
            state,
            value,
            last_report: now,
        });
        inner.pending_progress = Some(ProgressUpdate {
            state: Some(state),
            value,
        });
        drop(inner);
        self.shared.wake.notify_all();
    }

    fn observe_osc99(&self, params: &[Vec<u8>]) {
        let Some(meta) = params.get(1) else {
            return;
        };
        let meta = String::from_utf8_lossy(meta);
        let (mut id, mut kind, mut done, mut encoded) = (None, "title", true, false);
        for pair in meta.split(':') {
            match pair.split_once('=') {
                Some(("i", v)) => id = Some(v.to_string()),
                Some(("p", v)) => kind = v,
                Some(("d", v)) => done = v != "0",
                Some(("e", v)) => encoded = v == "1",
                _ => {}
            }
        }
        if kind != "title" && kind != "body" {
            return;
        }
        let raw_payload = params[2..]
            .iter()
            .map(|p| String::from_utf8_lossy(p))
            .collect::<Vec<_>>()
            .join(";");
        let payload = if encoded {
            let Ok(bytes) = STANDARD.decode(raw_payload.as_bytes()) else {
                return;
            };
            String::from_utf8_lossy(&bytes).into_owned()
        } else {
            raw_payload
        };

        let now = self.now();
        let mut inner = lock(&self.shared);
        if inner.closed {
            return;
        }
        let mut chunk = inner
            .pending99
            .take()
            .filter(|c| c.id == id && now.saturating_duration_since(c.since) <= OSC99_TTL)
            .unwrap_or(PendingOsc99 {
                id,
                title: String::new(),
                body: String::new(),
                since: now,
            });
        if kind == "title" {
            append_capped(&mut chunk.title, &payload, TITLE_MAX);
        } else {
            append_capped(&mut chunk.body, &payload, BODY_MAX);
        }
        if !done {
            inner.pending99 = Some(chunk);
            return;
        }
        if let Some(raw) = toast_of(&chunk.title, &chunk.body) {
            Self::push_locked(&mut inner, raw);
            drop(inner);
            self.shared.wake.notify_all();
        }
    }

    pub fn drain(&self, now: Instant) -> (Vec<OutAlert>, Option<Instant>) {
        drain_inner(&mut lock(&self.shared), now)
    }

    pub fn wait_drain(&self) -> Option<Vec<OutAlert>> {
        let mut inner = lock(&self.shared);
        loop {
            let now = self.now();
            let (out, deadline) = drain_inner(&mut inner, now);
            if !out.is_empty() {
                return Some(out);
            }
            if inner.finished {
                return None;
            }
            inner = match deadline {
                Some(at) => {
                    let wait = at.saturating_duration_since(now);
                    match self.shared.wake.wait_timeout(inner, wait) {
                        Ok((guard, _)) => guard,
                        Err(poisoned) => poisoned.into_inner().0,
                    }
                }
                None => self
                    .shared
                    .wake
                    .wait(inner)
                    .unwrap_or_else(|poisoned| poisoned.into_inner()),
            };
        }
    }

    pub fn close(&self) {
        lock(&self.shared).closed = true;
        self.shared.wake.notify_all();
    }
}

impl Default for AlertRelay {
    fn default() -> Self {
        Self::new()
    }
}

fn is_conemu_command(text: &str) -> bool {
    text.parse::<u32>()
        .is_ok_and(|n| CONEMU_COMMANDS.contains(&n))
}

fn append_capped(dst: &mut String, payload: &str, max_chars: usize) {
    let room = max_chars.saturating_sub(dst.chars().count());
    dst.push_str(&sanitize(payload, room));
}

/// These render as nothing or reorder the text around them, which lets a
/// program disguise or spoof a notification.
pub(crate) fn is_hidden_format(c: char) -> bool {
    matches!(
        c,
        '\u{00AD}'
            | '\u{034F}'
            | '\u{061C}'
            | '\u{115F}'..='\u{1160}'
            | '\u{17B4}'..='\u{17B5}'
            | '\u{180E}'
            | '\u{200B}'..='\u{200F}'
            | '\u{2028}'..='\u{202E}'
            | '\u{2060}'..='\u{2064}'
            | '\u{2066}'..='\u{206F}'
            | '\u{2800}'
            | '\u{3164}'
            | '\u{FEFF}'
            | '\u{FFA0}'
            | '\u{FFF9}'..='\u{FFFB}'
    )
}

pub fn sanitize(text: &str, max_chars: usize) -> String {
    text.chars()
        .filter(|c| !c.is_control() && !is_hidden_format(*c))
        .take(max_chars)
        .collect()
}

pub fn owner_of(term_key: &str) -> Option<&str> {
    let owner = term_key.split_once("::").map_or(term_key, |(o, _)| o);
    (owner != "free").then_some(owner)
}
