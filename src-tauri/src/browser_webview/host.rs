use std::path::PathBuf;
use std::sync::Arc;

use anyhow::Result;
use serde::{Deserialize, Serialize};

use super::bounds::Rect;
use super::policy::NavPolicy;
use super::visibility::Visibility;

/// Plain data so a creation spec stays `Send` and free of GTK types; the Linux host turns each
/// one into a `UserScript` of the view's own content manager.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageScript {
    pub source: String,
    pub world: Option<String>,
}

#[derive(Debug, Clone)]
pub struct CreateSpec {
    pub tab_id: String,
    pub label: String,
    // Kept for the agent-driven tools of FRI-691; no host reads it yet.
    #[allow(dead_code)]
    pub session_id: String,
    pub profile_dir: PathBuf,
    pub url: String,
    pub rect: Rect,
    pub visible: bool,
    pub focused: bool,
    pub policy: NavPolicy,
    #[allow(dead_code)]
    pub user_scripts: Vec<PageScript>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HistoryAction {
    Back,
    Forward,
    Reload,
    HardReload,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PageEvent {
    pub tab_id: String,
    pub url: String,
    pub title: Option<String>,
    pub loading: bool,
    pub can_back: bool,
    pub can_forward: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HistoryState {
    pub can_back: bool,
    pub can_forward: bool,
}

pub fn page_event_for_uri_change(
    tab_id: &str,
    url: &str,
    history: HistoryState,
    loading: bool,
) -> PageEvent {
    PageEvent {
        tab_id: tab_id.to_string(),
        url: url.to_string(),
        title: None,
        loading,
        can_back: history.can_back,
        can_forward: history.can_forward,
    }
}

pub fn page_event_for_title_change(current: &PageEvent, title: &str) -> PageEvent {
    PageEvent {
        title: Some(title.to_string()),
        ..current.clone()
    }
}

pub trait ChildEvents: Send + Sync {
    fn on_commit(&self, tab_id: &str);
    fn on_new_window(&self, tab_id: &str, url: &str);
    fn on_page_event(&self, event: PageEvent);
    fn on_download(&self, view_label: &str, url: &str);
}

pub trait EventEmitter: Send + Sync {
    fn emit_to(&self, target: &str, event: &str, payload: serde_json::Value);
}

pub trait ChildHost: Send + Sync {
    fn create(&self, spec: &CreateSpec, events: Arc<dyn ChildEvents>) -> Result<()>;
    fn apply(&self, label: &str, visibility: Visibility, rect: Rect) -> Result<()>;
    fn navigate(&self, label: &str, url: &str) -> Result<()>;
    fn history(&self, label: &str, action: HistoryAction) -> Result<()>;
    fn close(&self, label: &str) -> Result<()>;
    fn focus(&self, label: &str) -> Result<()>;
    fn focus_host(&self) -> Result<()>;
    fn window_active(&self) -> bool;
}
