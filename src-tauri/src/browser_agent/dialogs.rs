use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tokio::sync::Notify;

use super::error::ToolError;
use super::host::BrowserAgentHost;

pub const DIALOG_TTL: Duration = Duration::from_secs(60);
const MESSAGE_CUT: usize = 500;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DialogKind {
    Alert,
    Confirm,
    Prompt,
    BeforeUnload,
}

impl DialogKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Alert => "alert",
            Self::Confirm => "confirm",
            Self::Prompt => "prompt",
            Self::BeforeUnload => "beforeunload",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DialogInfo {
    pub id: u64,
    pub kind: DialogKind,
    pub message: String,
    pub default_text: Option<String>,
}

impl DialogInfo {
    pub fn brief(&self) -> Value {
        let mut out = json!({
            "type": self.kind.as_str(),
            "message": cut(&self.message),
        });
        if let Some(default) = &self.default_text {
            out["default_text"] = Value::String(cut(default));
        }
        out
    }
}

fn cut(text: &str) -> String {
    text.chars().take(MESSAGE_CUT).collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DialogAnswer {
    Accept { text: Option<String> },
    Dismiss,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DialogDecision {
    Handled,
    Native,
}

pub trait DialogSink: Send + Sync {
    fn answer(&self, id: u64, answer: DialogAnswer);
    fn forget(&self, id: u64);
}

pub struct NoSink;

impl DialogSink for NoSink {
    fn answer(&self, _id: u64, _answer: DialogAnswer) {}

    fn forget(&self, _id: u64) {}
}

struct Held {
    info: DialogInfo,
    since: Instant,
}

#[derive(Default)]
struct Inner {
    next_id: u64,
    held: HashMap<String, Held>,
}

/// One held dialog per tab. Every dialog carries its own id so a timer that outlived its dialog
/// can tell it apart from the next one on the same tab.
#[derive(Default)]
pub struct DialogSlot {
    inner: Mutex<Inner>,
    changed: Notify,
}

impl DialogSlot {
    pub fn new() -> Self {
        Self::default()
    }

    fn with<T>(&self, update: impl FnOnce(&mut Inner) -> T) -> T {
        update(&mut self.inner.lock().unwrap_or_else(PoisonError::into_inner))
    }

    pub fn hold(
        &self,
        tab: &str,
        kind: DialogKind,
        message: &str,
        default_text: Option<&str>,
        now: Instant,
    ) -> u64 {
        let id = self.with(|inner| {
            inner.next_id += 1;
            let id = inner.next_id;
            inner.held.insert(
                tab.to_string(),
                Held {
                    info: DialogInfo {
                        id,
                        kind,
                        message: cut(message),
                        default_text: default_text.map(cut),
                    },
                    since: now,
                },
            );
            id
        });
        self.changed.notify_waiters();
        id
    }

    pub fn info(&self, tab: &str) -> Option<DialogInfo> {
        self.with(|inner| inner.held.get(tab).map(|held| held.info.clone()))
    }

    pub fn status(&self, tab: &str) -> Value {
        match self.info(tab) {
            Some(info) => json!({
                "type": info.kind.as_str(),
                "message": cut(&info.message),
                "default_text": info.default_text.as_deref().map(cut),
            }),
            None => Value::Null,
        }
    }

    pub fn take(&self, tab: &str) -> Result<DialogInfo, ToolError> {
        let taken = self.with(|inner| inner.held.remove(tab).map(|held| held.info));
        taken.ok_or_else(|| ToolError::no_dialog("no dialog is held on this tab"))
    }

    pub fn expire(&self, now: Instant) -> Vec<(String, u64)> {
        let mut expired = self.with(|inner| {
            let tabs: Vec<String> = inner
                .held
                .iter()
                .filter(|(_, held)| now.saturating_duration_since(held.since) >= DIALOG_TTL)
                .map(|(tab, _)| tab.clone())
                .collect();
            tabs.into_iter()
                .filter_map(|tab| inner.held.remove(&tab).map(|held| (tab, held.info.id)))
                .collect::<Vec<_>>()
        });
        expired.sort();
        expired
    }

    pub fn release_if(&self, tab: &str, id: u64) -> bool {
        self.with(|inner| {
            if inner.held.get(tab).is_some_and(|held| held.info.id == id) {
                inner.held.remove(tab);
                return true;
            }
            false
        })
    }

    pub fn held(&self) -> Vec<(String, DialogInfo)> {
        let mut held: Vec<(String, DialogInfo)> = self.with(|inner| {
            inner
                .held
                .iter()
                .map(|(tab, held)| (tab.clone(), held.info.clone()))
                .collect()
        });
        held.sort_by_key(|(_, info)| info.id);
        held
    }

    pub fn any_held(&self) -> bool {
        self.with(|inner| !inner.held.is_empty())
    }

    pub fn clear(&self) {
        self.with(|inner| inner.held.clear());
    }

    pub fn release_tab(&self, tab: &str) -> Option<u64> {
        self.with(|inner| inner.held.remove(tab).map(|held| held.info.id))
    }

    pub async fn appeared(&self, tab: &str) {
        loop {
            let changed = self.changed.notified();
            tokio::pin!(changed);
            changed.as_mut().enable();
            if self.info(tab).is_some() {
                return;
            }
            changed.await;
        }
    }
}

const NEEDS_PAGE: [&str; 14] = [
    "browser_snapshot",
    "browser_click",
    "browser_type",
    "browser_fill",
    "browser_select",
    "browser_press_key",
    "browser_scroll",
    "browser_wait",
    "browser_hover",
    "browser_drag",
    "browser_console",
    "browser_evaluate",
    "browser_screenshot",
    "browser_upload",
];

/// A held dialog blocks the page's script thread, so a tool that runs script in the page would hang.
pub fn needs_page(tool: &str) -> bool {
    NEEDS_PAGE.contains(&tool)
}

/// The page process waits for the answer, so these cannot proceed until the dialog is closed.
pub fn dismisses_dialog(tool: &str, args: &Value) -> bool {
    match tool {
        "browser_navigate" | "browser_history" => true,
        "browser_tabs" => args.get("action").and_then(Value::as_str) == Some("close"),
        _ => false,
    }
}

pub fn dialog_decision(access_on: bool, acting_on_this_tab: bool) -> DialogDecision {
    if access_on && acting_on_this_tab {
        DialogDecision::Handled
    } else {
        DialogDecision::Native
    }
}

/// Answers the dialog `id` with a dismissal, unless a newer dialog replaced it on the tab.
pub fn dismiss_if_held<H: BrowserAgentHost + ?Sized>(host: &H, tab: &str, id: u64) -> bool {
    if !host.shared().dialogs.release_if(tab, id) {
        return false;
    }
    if let Err(error) = host.dialog_answer(tab, id, DialogAnswer::Dismiss) {
        tracing::warn!("dismissing the held dialog of {tab} failed: {error:?}");
    }
    true
}

pub fn expire_dialogs<H: BrowserAgentHost + ?Sized>(host: &H, now: Instant) -> usize {
    let expired = host.shared().dialogs.expire(now);
    for (tab, id) in &expired {
        if let Err(error) = host.dialog_answer(tab, *id, DialogAnswer::Dismiss) {
            tracing::warn!("dismissing the expired dialog of {tab} failed: {error:?}");
        }
        if let Some(session) = host.shared().session_of_tab(tab) {
            host.emit_state(&session);
        }
    }
    expired.len() + sweep_closed_tabs(host)
}

/// A tab closed by the user takes its page, and the dialog with it, without any answer.
fn sweep_closed_tabs<H: BrowserAgentHost + ?Sized>(host: &H) -> usize {
    let shared = host.shared();
    let mut swept = 0;
    for (tab, info) in shared.dialogs.held() {
        if host.tab_exists(&tab) || !shared.dialogs.release_if(&tab, info.id) {
            continue;
        }
        shared.dialog_sink().forget(info.id);
        swept += 1;
    }
    swept
}
