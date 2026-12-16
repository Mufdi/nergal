use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use url::Url;

use super::fake_host::FakeBrowserAgentHost;
use super::host::{BrowserAgentHost, EngineCall, EngineValue, HostError, PageInfo};
use super::shared::BrowserAgentShared;
use crate::browser_webview::host::HistoryAction;
use crate::browser_webview::registry::LoadState;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Hold {
    Dialogs(String),
    Choosers(String),
    Revoke(String),
}

/// Wraps the fake and records the order of the release calls, which the fake does not track.
pub(crate) struct RecordingHost {
    pub inner: Arc<FakeBrowserAgentHost>,
    holds: Mutex<Vec<Hold>>,
}

impl RecordingHost {
    pub(crate) fn new(inner: Arc<FakeBrowserAgentHost>) -> Arc<Self> {
        Arc::new(Self {
            inner,
            holds: Mutex::new(Vec::new()),
        })
    }

    pub(crate) fn holds(&self) -> Vec<Hold> {
        self.holds.lock().unwrap().clone()
    }
}

#[async_trait]
impl BrowserAgentHost for RecordingHost {
    fn shared(&self) -> &BrowserAgentShared {
        self.inner.shared()
    }

    fn set_on(&self, session: &str, enabled: bool) {
        if !enabled {
            self.holds
                .lock()
                .unwrap()
                .push(Hold::Revoke(session.to_string()));
        }
        self.inner.set_on(session, enabled);
    }

    fn revoke(&self, session: &str) {
        self.holds
            .lock()
            .unwrap()
            .push(Hold::Revoke(session.to_string()));
        self.inner.revoke(session);
    }

    fn release_held_dialogs(&self, session: &str) {
        self.holds
            .lock()
            .unwrap()
            .push(Hold::Dialogs(session.to_string()));
    }

    fn clear_armed_choosers(&self, session: &str) {
        self.holds
            .lock()
            .unwrap()
            .push(Hold::Choosers(session.to_string()));
    }

    fn tab_exists(&self, tab: &str) -> bool {
        self.inner.tab_exists(tab)
    }

    fn window_active(&self) -> bool {
        self.inner.window_active()
    }

    fn minimized_state_reported(&self) -> bool {
        self.inner.minimized_state_reported()
    }

    fn app_origin_blocked(&self, url: &Url) -> bool {
        self.inner.app_origin_blocked(url)
    }

    fn load_state(&self, tab: &str) -> Option<LoadState> {
        self.inner.load_state(tab)
    }

    fn page_info(&self, tab: &str) -> Option<PageInfo> {
        self.inner.page_info(tab)
    }

    fn crash_seq(&self, tab: &str) -> u64 {
        self.inner.crash_seq(tab)
    }

    async fn navigate(&self, tab: &str, url: &str) -> Result<(), HostError> {
        self.inner.navigate(tab, url).await
    }

    async fn history(&self, tab: &str, action: HistoryAction) -> Result<(), HostError> {
        self.inner.history(tab, action).await
    }

    async fn tab_open(&self, session: &str, url: &str) -> Result<String, HostError> {
        self.inner.tab_open(session, url).await
    }

    async fn tab_close(&self, session: &str, tab: &str) -> Result<(), HostError> {
        self.inner.tab_close(session, tab).await
    }

    async fn ensure_live(&self, session: &str, tab: &str) -> Result<(), HostError> {
        self.inner.ensure_live(session, tab).await
    }

    fn hold_lease(&self, session: &str, tab: &str) {
        self.inner.hold_lease(session, tab);
    }

    fn release_lease(&self, session: &str, tab: &str) {
        self.inner.release_lease(session, tab);
    }

    fn chord_register(&self) {
        self.inner.chord_register();
    }

    fn chord_unregister(&self) {
        self.inner.chord_unregister();
    }

    fn emit_state(&self, session: &str) {
        self.inner.emit_state(session);
    }

    async fn call_async(&self, tab: &str, call: EngineCall) -> Result<EngineValue, HostError> {
        self.inner.call_async(tab, call).await
    }
}
