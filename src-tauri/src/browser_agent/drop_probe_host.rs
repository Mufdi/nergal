use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use async_trait::async_trait;
use url::Url;

use super::fake_host::FakeBrowserAgentHost;
use super::host::{BrowserAgentHost, EngineCall, EngineValue, HostError, PageInfo};
use super::shared::BrowserAgentShared;
use crate::browser_webview::host::HistoryAction;
use crate::browser_webview::registry::LoadState;

struct DropCount(Arc<AtomicUsize>);

impl Drop for DropCount {
    fn drop(&mut self) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

/// The trait carries no cancel token: a cancelled engine call is a dropped future, so the only
/// observable cancellation is the drop of the future `call_async` returned.
pub(crate) struct DropProbeHost {
    pub inner: Arc<FakeBrowserAgentHost>,
    dropped: Arc<AtomicUsize>,
}

impl DropProbeHost {
    pub(crate) fn new(inner: Arc<FakeBrowserAgentHost>) -> Arc<Self> {
        Arc::new(Self {
            inner,
            dropped: Arc::new(AtomicUsize::new(0)),
        })
    }

    pub(crate) fn dropped_calls(&self) -> usize {
        self.dropped.load(Ordering::SeqCst)
    }
}

#[async_trait]
impl BrowserAgentHost for DropProbeHost {
    fn shared(&self) -> &BrowserAgentShared {
        self.inner.shared()
    }

    fn set_on(&self, session: &str, enabled: bool) {
        self.inner.set_on(session, enabled);
    }

    fn revoke(&self, session: &str) {
        self.inner.revoke(session);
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
        let _count = DropCount(self.dropped.clone());
        self.inner.call_async(tab, call).await
    }
}
