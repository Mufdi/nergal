use std::collections::HashMap;
use std::time::{Duration, Instant};

use super::host::PageEvent;

pub const MAX_TITLE_CHARS: usize = 512;
pub const MAX_URL_BYTES: usize = 8 * 1024;

#[cfg(not(test))]
pub const EMIT_INTERVAL: Duration = Duration::from_millis(100);
#[cfg(test)]
pub const EMIT_INTERVAL: Duration = Duration::ZERO;

pub fn truncate_title(title: &str) -> String {
    title.chars().take(MAX_TITLE_CHARS).collect()
}

#[derive(Debug, PartialEq, Eq)]
pub enum Submit {
    Emit(PageEvent),
    /// First held event of a window: the caller must call `flush` after this delay.
    FlushAfter(Duration),
    /// A flush is already scheduled and will carry this newer state.
    Held,
}

struct TabState {
    last_emit: Instant,
    pending: Option<PageEvent>,
}

/// A page can change its title or URL in a tight loop; the panel needs the last state
/// of each window, not every step.
pub struct PageEventCoalescer {
    interval: Duration,
    tabs: HashMap<String, TabState>,
}

impl PageEventCoalescer {
    pub fn new(interval: Duration) -> Self {
        Self {
            interval,
            tabs: HashMap::new(),
        }
    }

    pub fn submit(&mut self, mut event: PageEvent, now: Instant) -> Submit {
        event.title = event.title.map(|title| truncate_title(&title));
        let tab = event.tab_id.clone();
        let Some(state) = self.tabs.get_mut(&tab) else {
            self.tabs.insert(
                tab,
                TabState {
                    last_emit: now,
                    pending: None,
                },
            );
            return Submit::Emit(event);
        };
        let elapsed = now.saturating_duration_since(state.last_emit);
        if state.pending.is_none() && elapsed >= self.interval {
            state.last_emit = now;
            return Submit::Emit(event);
        }
        let first = state.pending.is_none();
        state.pending = Some(event);
        if first {
            Submit::FlushAfter(self.interval.saturating_sub(elapsed))
        } else {
            Submit::Held
        }
    }

    pub fn flush(&mut self, tab: &str, now: Instant) -> Option<PageEvent> {
        let state = self.tabs.get_mut(tab)?;
        let event = state.pending.take()?;
        state.last_emit = now;
        Some(event)
    }
}
