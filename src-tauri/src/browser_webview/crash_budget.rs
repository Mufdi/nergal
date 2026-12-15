#![allow(dead_code)] // Only the GTK crash signal of FRI-694 reaches this.

use std::time::{Duration, Instant};

const MAX_RELOADS: usize = 3;
const WINDOW: Duration = Duration::from_secs(60);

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

    pub fn on_crash(&mut self, now: Instant) -> CrashAction {
        self.crashes
            .retain(|at| now.saturating_duration_since(*at) < WINDOW);
        let exhausted = self.crashes.len() >= MAX_RELOADS;
        self.crashes.push(now);
        if exhausted {
            CrashAction::CrashPage(crash_page_url())
        } else {
            CrashAction::Reload
        }
    }
}

pub fn crash_page_url() -> String {
    "data:text/html,%3Ctitle%3EPage crashed%3C/title%3E%3Cbody style=font-family:sans-serif;padding:2em%3E%3Ch2%3EThis page crashed repeatedly%3C/h2%3E%3Cp%3EReload the tab to try again.%3C/p%3E".to_string()
}
