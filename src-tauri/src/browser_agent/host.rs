use std::path::PathBuf;
use std::sync::Arc;

use async_trait::async_trait;
use serde_json::Value;
use url::Url;

use super::access::BrowserAgentAccess;
use super::dialogs::{DialogAnswer, dismiss_if_held};
use super::shared::BrowserAgentShared;
use super::tabs::Mirror;
use super::uploads::{FileProbe, NoFiles, PassThrough, UploadStore};
use crate::browser_webview::host::HistoryAction;
use crate::browser_webview::registry::LoadState;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostError {
    /// The page has no runtime yet (a load is in progress).
    NoRuntime,
    /// The document went away while the script ran.
    DocumentGone,
    Engine(String),
    Unavailable(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineValue {
    Undefined,
    Json(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct EngineCall {
    pub body: String,
    pub args: Value,
    pub world: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageInfo {
    pub url: String,
    pub title: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapshotRegion {
    Visible,
    FullDocument,
}

/// The engine's snapshot surface: cairo ARGB32 premultiplied, four bytes per pixel, rows without padding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawSnapshot {
    pub width: u32,
    pub height: u32,
    pub argb32: Vec<u8>,
}

/// The daemon reaches the browser panel only through this seam. A call that is cancelled is
/// dropped, and the real host cancels its engine call when the future goes away. The trait has
/// no focus method on purpose: the agent never moves the user's keyboard focus.
#[async_trait]
pub trait BrowserAgentHost: Send + Sync {
    fn shared(&self) -> &BrowserAgentShared;

    fn access(&self) -> &BrowserAgentAccess {
        &self.shared().access
    }

    fn is_on(&self, session: &str) -> bool {
        self.access().is_on(session)
    }

    fn set_on(&self, session: &str, enabled: bool);

    fn revoke(&self, session: &str);

    /// Dismisses every dialog held on a tab of `session`. Stop, the toggle and the prune call it
    /// before `revoke`, because the pure permission book cannot reach a dialog.
    fn release_held_dialogs(&self, session: &str) {
        for tab in self.view(session).tabs {
            if let Some(info) = self.shared().dialogs.info(&tab.tab_id) {
                dismiss_if_held(self, &tab.tab_id, info.id);
            }
        }
    }

    /// Forgets the file choosers `session` armed. Same call sites as `release_held_dialogs`.
    fn clear_armed_choosers(&self, session: &str) {
        for tab in self.view(session).tabs {
            self.shared().arms.clear(&tab.tab_id);
        }
    }

    /// WebKit reads a chooser's path when the form is submitted, which can be after Stop or after
    /// the permission went off, so the copies go only when the session itself closes.
    fn clear_upload_copies(&self, session: &str) {
        self.upload_store().clear_session(session);
    }

    fn view(&self, session: &str) -> Mirror {
        self.shared().mirror(session)
    }

    fn tab_exists(&self, tab: &str) -> bool;

    fn window_active(&self) -> bool;

    /// X11 reports a minimized window; Wayland does not.
    fn minimized_state_reported(&self) -> bool;

    fn app_origin_blocked(&self, url: &Url) -> bool;

    fn load_state(&self, tab: &str) -> Option<LoadState>;

    fn page_info(&self, tab: &str) -> Option<PageInfo>;

    fn crash_seq(&self, tab: &str) -> u64;

    async fn navigate(&self, tab: &str, url: &str) -> Result<(), HostError>;

    async fn history(&self, tab: &str, action: HistoryAction) -> Result<(), HostError>;

    async fn tab_open(&self, session: &str, url: &str) -> Result<String, HostError>;

    async fn tab_close(&self, session: &str, tab: &str) -> Result<(), HostError>;

    async fn ensure_live(&self, session: &str, tab: &str) -> Result<(), HostError>;

    fn hold_lease(&self, session: &str, tab: &str);

    fn release_lease(&self, session: &str, tab: &str);

    fn chord_register(&self);

    fn chord_unregister(&self);

    fn emit_state(&self, session: &str);

    async fn call_async(&self, tab: &str, call: EngineCall) -> Result<EngineValue, HostError>;

    /// The page controls what the agent's code returns, so a host that talks to a real engine
    /// bounds the value inside the page before it crosses into this process.
    async fn evaluate_async(&self, tab: &str, code: &str) -> Result<EngineValue, HostError> {
        self.call_async(tab, super::calls::evaluate_call(code))
            .await
    }

    async fn snapshot(
        &self,
        _tab: &str,
        _region: SnapshotRegion,
    ) -> Result<RawSnapshot, HostError> {
        Err(unavailable())
    }

    fn dialog_answer(&self, _tab: &str, _id: u64, _answer: DialogAnswer) -> Result<(), HostError> {
        Err(unavailable())
    }

    fn protected_roots(&self) -> Vec<PathBuf> {
        Vec::new()
    }

    fn file_probe(&self) -> Arc<dyn FileProbe> {
        Arc::new(NoFiles)
    }

    fn upload_store(&self) -> Arc<dyn UploadStore> {
        Arc::new(PassThrough)
    }
}

/// The default on a context that has no browser panel (the CLI daemon, tests that do not need one).
#[derive(Default)]
pub struct NoopBrowserAgentHost {
    shared: BrowserAgentShared,
}

#[async_trait]
impl BrowserAgentHost for NoopBrowserAgentHost {
    fn shared(&self) -> &BrowserAgentShared {
        &self.shared
    }

    fn set_on(&self, session: &str, enabled: bool) {
        if enabled {
            self.shared.access.grant(session);
        } else {
            self.shared.access.revoke(session);
        }
    }

    fn revoke(&self, session: &str) {
        self.shared.access.revoke(session);
    }

    fn tab_exists(&self, _tab: &str) -> bool {
        false
    }

    fn window_active(&self) -> bool {
        false
    }

    fn minimized_state_reported(&self) -> bool {
        false
    }

    fn app_origin_blocked(&self, _url: &Url) -> bool {
        false
    }

    fn load_state(&self, _tab: &str) -> Option<LoadState> {
        None
    }

    fn page_info(&self, _tab: &str) -> Option<PageInfo> {
        None
    }

    fn crash_seq(&self, _tab: &str) -> u64 {
        0
    }

    async fn navigate(&self, _tab: &str, _url: &str) -> Result<(), HostError> {
        Err(unavailable())
    }

    async fn history(&self, _tab: &str, _action: HistoryAction) -> Result<(), HostError> {
        Err(unavailable())
    }

    async fn tab_open(&self, _session: &str, _url: &str) -> Result<String, HostError> {
        Err(unavailable())
    }

    async fn tab_close(&self, _session: &str, _tab: &str) -> Result<(), HostError> {
        Err(unavailable())
    }

    async fn ensure_live(&self, _session: &str, _tab: &str) -> Result<(), HostError> {
        Err(unavailable())
    }

    fn hold_lease(&self, _session: &str, _tab: &str) {}

    fn release_lease(&self, _session: &str, _tab: &str) {}

    fn chord_register(&self) {}

    fn chord_unregister(&self) {}

    fn emit_state(&self, _session: &str) {}

    async fn call_async(&self, _tab: &str, _call: EngineCall) -> Result<EngineValue, HostError> {
        Err(unavailable())
    }
}

fn unavailable() -> HostError {
    HostError::Unavailable("the browser panel is not available in this process".into())
}

pub type SharedBrowserHost = Arc<dyn BrowserAgentHost>;
