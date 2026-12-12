use std::sync::Arc;
use std::time::Instant;

use termwiz::escape::Action;
use wezterm_term::{Alert, AlertHandler};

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

struct BellHandler;

impl AlertHandler for BellHandler {
    fn alert(&mut self, _alert: Alert) {}
}

#[derive(Clone)]
pub struct AlertRelay {
    clock: Clock,
}

impl AlertRelay {
    pub fn new() -> Self {
        Self::with_clock(Arc::new(Instant::now))
    }

    pub fn with_clock(clock: Clock) -> Self {
        Self { clock }
    }

    pub fn bell_handler(&self) -> Box<dyn AlertHandler> {
        Box::new(BellHandler)
    }

    pub fn observe(&self, _action: &Action) {
        let _ = &self.clock;
    }

    pub fn drain(&self, _now: Instant) -> (Vec<OutAlert>, Option<Instant>) {
        (Vec::new(), None)
    }

    pub fn wait_drain(&self) -> Option<Vec<OutAlert>> {
        None
    }

    pub fn close(&self) {}
}

impl Default for AlertRelay {
    fn default() -> Self {
        Self::new()
    }
}

pub fn sanitize(text: &str, _max_chars: usize) -> String {
    text.to_string()
}

pub fn owner_of(_term_key: &str) -> Option<&str> {
    None
}
