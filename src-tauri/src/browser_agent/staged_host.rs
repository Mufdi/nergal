use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use url::Url;

use super::fake_host::{FakeBrowserAgentHost, Load, Rig};
use super::host::{BrowserAgentHost, EngineCall, EngineValue, HostError, PageInfo};
use super::shared::BrowserAgentShared;
use crate::browser_webview::host::HistoryAction;
use crate::browser_webview::registry::LoadState;
use crate::mcp::DaemonContext;

#[derive(Default)]
struct Overrides {
    loads: HashMap<String, LoadState>,
    pages: HashMap<String, PageInfo>,
    crash: HashMap<String, u64>,
}

/// Wraps the fake to express what the fake cannot: a load that starts, commits and finishes at
/// different moments, a crash flag that goes down again, and a Stop landing inside `ensure_live`.
pub(crate) struct StagedHost {
    inner: Arc<FakeBrowserAgentHost>,
    overrides: Arc<Mutex<Overrides>>,
    delay: Mutex<Option<Duration>>,
    loaded_title: Mutex<String>,
    stop_in_ensure_live: AtomicBool,
    stop_in_tab_open: AtomicBool,
    history_urls: Mutex<VecDeque<String>>,
}

impl StagedHost {
    pub(crate) fn new(inner: Arc<FakeBrowserAgentHost>) -> Arc<Self> {
        inner.set_load(Load::Never);
        Arc::new(Self {
            inner,
            overrides: Arc::new(Mutex::new(Overrides::default())),
            delay: Mutex::new(None),
            loaded_title: Mutex::new("Loaded page".to_string()),
            stop_in_ensure_live: AtomicBool::new(false),
            stop_in_tab_open: AtomicBool::new(false),
            history_urls: Mutex::new(VecDeque::new()),
        })
    }

    pub(crate) fn stage_loads(&self, delay: Duration, title: &str) {
        *self.delay.lock().unwrap() = Some(delay);
        *self.loaded_title.lock().unwrap() = title.to_string();
    }

    /// The frontend opens the tab and only then does the Stop land, before the reply returns.
    pub(crate) fn stop_during_tab_open(&self) {
        self.stop_in_tab_open.store(true, Ordering::SeqCst);
    }

    pub(crate) fn script_history_urls(&self, urls: &[&str]) {
        self.history_urls
            .lock()
            .unwrap()
            .extend(urls.iter().map(|url| url.to_string()));
    }

    pub(crate) fn set_crash(&self, tab: &str, value: u64) {
        self.overrides
            .lock()
            .unwrap()
            .crash
            .insert(tab.to_string(), value);
    }

    pub(crate) fn stop_during_ensure_live(&self) {
        self.stop_in_ensure_live.store(true, Ordering::SeqCst);
    }

    fn started(&self, tab: &str, url: &str, keep_page: bool) {
        let base = self.load_state(tab).unwrap_or(LoadState {
            loading: false,
            load_seq: 0,
            commit_seq: 0,
            url_seq: 0,
        });
        let mut overrides = self.overrides.lock().unwrap();
        overrides.loads.insert(
            tab.to_string(),
            LoadState {
                loading: true,
                url_seq: base.url_seq + 1,
                ..base
            },
        );
        if !keep_page {
            overrides.pages.insert(
                tab.to_string(),
                PageInfo {
                    url: url.to_string(),
                    title: String::new(),
                },
            );
        }
    }

    fn stage(&self, tab: &str, url: &str, keep_page: bool) {
        let Some(delay) = *self.delay.lock().unwrap() else {
            return;
        };
        self.started(tab, url, keep_page);
        let overrides = self.overrides.clone();
        let title = self.loaded_title.lock().unwrap().clone();
        let (tab, url) = (tab.to_string(), url.to_string());
        tokio::spawn(async move {
            tokio::time::sleep(delay / 2).await;
            if let Some(load) = overrides.lock().unwrap().loads.get_mut(&tab) {
                load.commit_seq += 1;
            }
            tokio::time::sleep(delay / 2).await;
            let mut overrides = overrides.lock().unwrap();
            if let Some(load) = overrides.loads.get_mut(&tab) {
                load.loading = false;
                load.load_seq += 1;
            }
            overrides.pages.insert(tab, PageInfo { url, title });
        });
    }
}

pub(crate) fn rig_with_host(rig: Rig, host: Arc<StagedHost>) -> Rig {
    let ctx = DaemonContext {
        ctl: rig.env.ctx.ctl.clone().with_browser(host),
        ..rig.env.ctx.clone()
    };
    Rig { ctx, ..rig }
}

#[async_trait]
impl BrowserAgentHost for StagedHost {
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
        let staged = self.overrides.lock().unwrap().loads.get(tab).copied();
        staged.or_else(|| self.inner.load_state(tab))
    }

    fn page_info(&self, tab: &str) -> Option<PageInfo> {
        let staged = self.overrides.lock().unwrap().pages.get(tab).cloned();
        staged.or_else(|| self.inner.page_info(tab))
    }

    fn crash_seq(&self, tab: &str) -> u64 {
        let staged = self.overrides.lock().unwrap().crash.get(tab).copied();
        staged.unwrap_or_else(|| self.inner.crash_seq(tab))
    }

    async fn navigate(&self, tab: &str, url: &str) -> Result<(), HostError> {
        self.inner.navigate(tab, url).await?;
        self.stage(tab, url, true);
        Ok(())
    }

    async fn history(&self, tab: &str, action: HistoryAction) -> Result<(), HostError> {
        self.inner.history(tab, action).await?;
        let scripted = self.history_urls.lock().unwrap().pop_front();
        if let Some(url) = scripted.or_else(|| self.inner.page_info(tab).map(|info| info.url)) {
            self.stage(tab, &url, true);
        }
        Ok(())
    }

    async fn tab_open(&self, session: &str, url: &str) -> Result<String, HostError> {
        let tab = self.inner.tab_open(session, url).await?;
        if self.stop_in_tab_open.swap(false, Ordering::SeqCst) {
            self.inner.revoke(session);
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        self.stage(&tab, url, false);
        Ok(tab)
    }

    async fn tab_close(&self, session: &str, tab: &str) -> Result<(), HostError> {
        self.inner.tab_close(session, tab).await
    }

    async fn ensure_live(&self, session: &str, tab: &str) -> Result<(), HostError> {
        self.inner.ensure_live(session, tab).await?;
        if self.stop_in_ensure_live.swap(false, Ordering::SeqCst) {
            self.inner.revoke(session);
        }
        Ok(())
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
