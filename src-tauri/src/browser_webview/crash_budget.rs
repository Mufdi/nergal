use std::time::Instant;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CrashAction {
    Reload,
    CrashPage(String),
}

#[derive(Debug, Clone, Default)]
pub struct CrashBudget {
    crashes: Vec<Instant>,
}

impl CrashBudget {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn on_crash(&mut self, _now: Instant) -> CrashAction {
        CrashAction::Reload
    }
}

pub fn crash_page_url() -> String {
    String::new()
}
