use std::ops::Deref;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use url::Url;

use super::dialogs::DialogAnswer;
use super::engine_host::EngineHost;
use super::fake_host::{Rig, rig_on};
use super::host::{
    BrowserAgentHost, EngineCall, EngineValue, HostError, PageInfo, RawSnapshot, SnapshotRegion,
};
use super::shared::BrowserAgentShared;
use super::uploads::{FileProbe, UploadStore};
use crate::browser_webview::host::HistoryAction;
use crate::browser_webview::registry::LoadState;

/// The engine host with the seams the round-1 fixes of FRI-698 need to vary: a snapshot that
/// hangs while the page crashes, and the probe and the upload store.
pub(crate) struct PatchHost {
    pub inner: Arc<EngineHost>,
    crash_in_snapshot: bool,
    probe: Option<Arc<dyn FileProbe>>,
    store: Option<Arc<dyn UploadStore>>,
    in_ensure_live: Mutex<Option<Box<dyn FnOnce() + Send>>>,
}

impl PatchHost {
    pub(crate) fn raising_while_the_tab_goes_live(
        inner: Arc<EngineHost>,
        effect: impl FnOnce() + Send + 'static,
    ) -> Arc<Self> {
        Arc::new(Self {
            inner,
            crash_in_snapshot: false,
            probe: None,
            store: None,
            in_ensure_live: Mutex::new(Some(Box::new(effect))),
        })
    }

    pub(crate) fn crashing_snapshot(inner: Arc<EngineHost>) -> Arc<Self> {
        Arc::new(Self {
            inner,
            crash_in_snapshot: true,
            probe: None,
            store: None,
            in_ensure_live: Mutex::new(None),
        })
    }

    pub(crate) fn with_files(
        inner: Arc<EngineHost>,
        probe: Arc<dyn FileProbe>,
        store: Arc<dyn UploadStore>,
    ) -> Arc<Self> {
        Arc::new(Self {
            inner,
            crash_in_snapshot: false,
            probe: Some(probe),
            store: Some(store),
            in_ensure_live: Mutex::new(None),
        })
    }
}

#[async_trait]
impl BrowserAgentHost for PatchHost {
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
        let effect = self.in_ensure_live.lock().unwrap().take();
        if let Some(effect) = effect {
            effect();
        }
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

    async fn snapshot(&self, tab: &str, region: SnapshotRegion) -> Result<RawSnapshot, HostError> {
        if self.crash_in_snapshot {
            self.inner.inner.bump_crash(tab);
            return std::future::pending().await;
        }
        self.inner.snapshot(tab, region).await
    }

    fn dialog_answer(&self, tab: &str, id: u64, answer: DialogAnswer) -> Result<(), HostError> {
        self.inner.dialog_answer(tab, id, answer)
    }

    fn protected_roots(&self) -> Vec<PathBuf> {
        self.inner.protected_roots()
    }

    fn file_probe(&self) -> Arc<dyn FileProbe> {
        self.probe
            .clone()
            .unwrap_or_else(|| self.inner.file_probe())
    }

    fn upload_store(&self) -> Arc<dyn UploadStore> {
        self.store
            .clone()
            .unwrap_or_else(|| self.inner.upload_store())
    }
}

pub(crate) struct PatchRig {
    pub rig: Rig,
    pub engine: Arc<EngineHost>,
    pub host: Arc<PatchHost>,
}

impl Deref for PatchRig {
    type Target = Rig;

    fn deref(&self) -> &Rig {
        &self.rig
    }
}

pub(crate) fn patch_rig(build: impl FnOnce(Arc<EngineHost>) -> Arc<PatchHost>) -> PatchRig {
    let rig = rig_on();
    let engine = EngineHost::new(rig.fake.clone());
    let host = build(engine.clone());
    let ctx = crate::mcp::DaemonContext {
        ctl: rig.env.ctx.ctl.clone().with_browser(host.clone()),
        ..rig.env.ctx.clone()
    };
    PatchRig {
        rig: Rig { ctx, ..rig },
        engine,
        host,
    }
}
