use std::cell::Cell;
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use async_trait::async_trait;
use serde_json::{Value, json};
use tauri::{AppHandle, Emitter, Manager};
use url::Url;

use super::access::BrowserAgentAccess;
use super::dialogs::{DialogAnswer, DialogSink, expire_dialogs};
#[cfg(target_os = "linux")]
use super::engine_linux as engine;
#[cfg(not(target_os = "linux"))]
use super::engine_stub as engine;
use super::host::{
    BrowserAgentHost, EngineCall, EngineValue, HostError, PageInfo, RawSnapshot, SnapshotRegion,
};
use super::lease_settle::{hold_while_current, is_current};
use super::shared::{BrowserAgentShared, state_payload};
use super::stop;
use super::uploads::{FileProbe, PrivateCopies, RealFiles, UploadStore, with_upload_root};
use crate::browser_webview::bounds::Rect;
use crate::browser_webview::commands::{
    BrowserEnv, OpenRequest, close_tab, env_from, history_action, navigate_tab, open_tab, recreate,
};
use crate::browser_webview::create::apply_current;
use crate::browser_webview::host::HistoryAction;
use crate::browser_webview::registry::{EntryState, LoadState};
use crate::ctl::host::CtlHost;
use crate::db::SharedDb;

const FRONTEND_WAIT: Duration = Duration::from_secs(10);
const TICK: Duration = Duration::from_millis(300);
const COMMIT_WAIT: Duration = Duration::from_secs(5);
const COMMIT_POLL: Duration = Duration::from_millis(50);
const PENDING_WAIT: Duration = Duration::from_secs(5);
const DEFAULT_RECT: Rect = Rect {
    x: 0,
    y: 0,
    w: 1280,
    h: 800,
};

/// The tabs that hold a registry lease. The runner asks for a lease on every action but the
/// registry counts holders, so a second ask for a held tab must not add a second count.
#[derive(Default)]
pub(crate) struct LeaseBook(Mutex<HashSet<String>>);

impl LeaseBook {
    /// Whether this call added the lease. A caller that finds the tab already held did not add
    /// it, so it must not give it back.
    pub(crate) fn hold(&self, browser: &BrowserEnv, tab: &str) -> bool {
        let mut held = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if held.contains(tab) || browser.registry.add_lease(tab) == 0 {
            return false;
        }
        held.insert(tab.to_string());
        drop(held);
        relayout(browser, tab);
        true
    }

    pub(crate) fn release(&self, browser: &BrowserEnv, tab: &str) {
        let mut held = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if !held.remove(tab) {
            return;
        }
        browser.registry.release_lease(tab);
        drop(held);
        relayout(browser, tab);
    }
}

fn relayout(browser: &BrowserEnv, tab: &str) {
    if let Err(err) = apply_current(browser, tab) {
        tracing::warn!("re-laying out {tab} after a lease change failed: {err}");
    }
}

struct AppDialogSink {
    app: AppHandle,
}

impl DialogSink for AppDialogSink {
    fn answer(&self, id: u64, answer: DialogAnswer) {
        if let Err(error) = engine::dialog_answer(&self.app, id, answer) {
            tracing::warn!("answering the held dialog {id} failed: {error:?}");
        }
    }

    fn forget(&self, id: u64) {
        engine::forget_dialog(&self.app, id);
    }
}

pub struct AppBrowserAgentHost {
    app: AppHandle,
    shared: Arc<BrowserAgentShared>,
    frontend: Arc<dyn CtlHost>,
    leases: Arc<LeaseBook>,
    uploads: Arc<PrivateCopies>,
}

impl AppBrowserAgentHost {
    pub fn new(
        app: AppHandle,
        shared: Arc<BrowserAgentShared>,
        frontend: Arc<dyn CtlHost>,
    ) -> Self {
        shared.attach_dialog_sink(Arc::new(AppDialogSink { app: app.clone() }));
        let uploads = Arc::new(PrivateCopies::new(
            dirs::cache_dir()
                .unwrap_or_else(std::env::temp_dir)
                .join("nergal")
                .join("browser-uploads"),
        ));
        uploads.clear_all();
        Self {
            app,
            shared,
            frontend,
            leases: Arc::new(LeaseBook::default()),
            uploads,
        }
    }

    fn env(&self) -> Result<BrowserEnv, HostError> {
        env_from(&self.app).map_err(HostError::Unavailable)
    }

    fn revoke_quietly(&self, session: &str) {
        let report = self.shared.access.revoke(session);
        for (session, tab) in &report.release {
            self.release_lease(session, tab);
        }
        self.shared.unpin_session(session);
    }

    async fn committed_label(&self, tab: &str) -> Result<String, HostError> {
        let browser = self.env()?;
        let deadline = tokio::time::Instant::now() + COMMIT_WAIT;
        while browser
            .registry
            .load_state(tab)
            .is_none_or(|state| state.commit_seq == 0)
        {
            if tokio::time::Instant::now() >= deadline {
                return Err(HostError::NoRuntime);
            }
            tokio::time::sleep(COMMIT_POLL).await;
        }
        browser
            .registry
            .label_of(tab)
            .ok_or(HostError::DocumentGone)
    }

    async fn frontend_tab_call(&self, command: &str, args: Value) -> Result<Value, HostError> {
        self.frontend
            .frontend_call(command, args, FRONTEND_WAIT)
            .await
            .map_err(|e| HostError::Unavailable(e.message))
    }

    /// Wakes on `kick` and ticks until nothing is pending, so an idle app burns no timer.
    pub fn spawn_ticker(host: Arc<Self>) {
        tauri::async_runtime::spawn(async move {
            loop {
                host.shared.kicked().await;
                loop {
                    tokio::time::sleep(TICK).await;
                    let now = host.shared.access.now();
                    stop::apply_tick(&*host, now);
                    expire_dialogs(&*host, now);
                    if !host.shared.access.has_pending() && !host.shared.dialogs.any_held() {
                        break;
                    }
                }
            }
        });
    }
}

#[async_trait]
impl BrowserAgentHost for AppBrowserAgentHost {
    fn shared(&self) -> &BrowserAgentShared {
        &self.shared
    }

    fn set_on(&self, session: &str, enabled: bool) {
        if enabled {
            self.shared.access.grant(session);
        } else {
            self.revoke_quietly(session);
        }
    }

    fn revoke(&self, session: &str) {
        self.revoke_quietly(session);
        self.emit_state(session);
    }

    fn tab_exists(&self, tab: &str) -> bool {
        self.env().is_ok_and(|env| env.registry.exists(tab))
    }

    fn window_active(&self) -> bool {
        self.env().is_ok_and(|env| env.window_active())
    }

    fn minimized_state_reported(&self) -> bool {
        std::env::var("XDG_SESSION_TYPE").is_ok_and(|kind| kind != "wayland")
    }

    fn app_origin_blocked(&self, url: &Url) -> bool {
        self.env().map_or(true, |env| !env.policy.allows(url))
    }

    fn load_state(&self, tab: &str) -> Option<LoadState> {
        self.env().ok()?.registry.load_state(tab)
    }

    fn page_info(&self, tab: &str) -> Option<PageInfo> {
        let registry = self.env().ok()?.registry;
        Some(PageInfo {
            url: registry.current_url(tab)?,
            title: registry.page_title(tab).unwrap_or_default(),
        })
    }

    fn crash_seq(&self, tab: &str) -> u64 {
        self.shared.crash_seq(tab)
    }

    async fn navigate(&self, tab: &str, url: &str) -> Result<(), HostError> {
        let env = self.env()?;
        let (tab, url) = (tab.to_string(), url.to_string());
        tauri::async_runtime::spawn_blocking(move || navigate_tab(&env, &tab, &url))
            .await
            .map_err(|e| HostError::Engine(e.to_string()))?
            .map_err(HostError::Engine)
    }

    async fn history(&self, tab: &str, action: HistoryAction) -> Result<(), HostError> {
        let env = self.env()?;
        let tab = tab.to_string();
        tauri::async_runtime::spawn_blocking(move || history_action(&env, &tab, action))
            .await
            .map_err(|e| HostError::Engine(e.to_string()))?
            .map_err(HostError::Engine)
    }

    async fn tab_open(&self, session: &str, url: &str) -> Result<String, HostError> {
        let reply = self
            .frontend_tab_call(
                "browser.tab-open",
                json!({"session_id": session, "url": url}),
            )
            .await?;
        reply
            .get("tab_id")
            .and_then(Value::as_str)
            .map(str::to_string)
            .ok_or_else(|| HostError::Unavailable("the window did not return a tab id".into()))
    }

    async fn tab_close(&self, session: &str, tab: &str) -> Result<(), HostError> {
        self.frontend_tab_call(
            "browser.tab-close",
            json!({"session_id": session, "tab_id": tab}),
        )
        .await
        .map(|_| ())
    }

    async fn ensure_live(&self, session: &str, tab: &str) -> Result<(), HostError> {
        let url = self
            .shared
            .mirror(session)
            .tabs
            .into_iter()
            .find(|entry| entry.tab_id == tab)
            .map(|entry| entry.url)
            .ok_or_else(|| HostError::Unavailable(format!("this session has no tab `{tab}`")))?;
        let browser = self.env()?;
        let db = self
            .app
            .try_state::<SharedDb>()
            .map(|state| state.inner().clone())
            .ok_or_else(|| HostError::Unavailable("the database is not available".into()))?;
        let generation = self
            .shared
            .access
            .admit(session)
            .ok_or_else(|| HostError::Unavailable("the user stopped the agent".into()))?
            .generation;
        let shared = self.shared.clone();
        let leases = self.leases.clone();
        let (session, tab) = (session.to_string(), tab.to_string());
        tauri::async_runtime::spawn_blocking(move || {
            let hold = Hold {
                access: &shared.access,
                generation,
            };
            make_live_under(
                &browser,
                &db,
                &leases,
                Some(&hold),
                dirs::data_dir(),
                &session,
                &tab,
                &url,
            )
        })
        .await
        .map_err(|e| HostError::Engine(e.to_string()))?
    }

    fn hold_lease(&self, _session: &str, tab: &str) {
        if let Ok(browser) = self.env() {
            self.leases.hold(&browser, tab);
        }
    }

    fn release_lease(&self, _session: &str, tab: &str) {
        if let Ok(browser) = self.env() {
            self.leases.release(&browser, tab);
        }
    }

    fn chord_register(&self) {
        let app = self.app.clone();
        let result = crate::browser::agent_stop_chord_register(&self.app, move || {
            if let Some(host) = tauri::Manager::try_state::<Arc<AppBrowserAgentHost>>(&app) {
                stop::stop_all_active(&**host, host.shared.access.now());
            }
        });
        if let Err(e) = result {
            tracing::warn!("agent stop chord not registered: {e}");
        }
    }

    fn chord_unregister(&self) {
        crate::browser::agent_stop_chord_unregister(&self.app);
    }

    fn emit_state(&self, session: &str) {
        let payload = state_payload(&self.shared, session, self.shared.access.now());
        if let Err(e) = self.app.emit("browser:agent-state", payload) {
            tracing::warn!("emitting browser:agent-state failed: {e}");
        }
    }

    async fn call_async(&self, tab: &str, call: EngineCall) -> Result<EngineValue, HostError> {
        let label = self.committed_label(tab).await?;
        engine::call(&self.app, &label, call).await
    }

    async fn evaluate_async(&self, tab: &str, code: &str) -> Result<EngineValue, HostError> {
        let label = self.committed_label(tab).await?;
        engine::evaluate(&self.app, &label, code).await
    }

    async fn snapshot(&self, tab: &str, region: SnapshotRegion) -> Result<RawSnapshot, HostError> {
        let label = self.committed_label(tab).await?;
        engine::snapshot(&self.app, &label, region).await
    }

    fn dialog_answer(&self, _tab: &str, id: u64, answer: DialogAnswer) -> Result<(), HostError> {
        engine::dialog_answer(&self.app, id, answer)
    }

    fn protected_roots(&self) -> Vec<PathBuf> {
        with_upload_root(crate::ctl::confine::protected_roots(), &*self.uploads)
    }

    fn upload_store(&self) -> Arc<dyn UploadStore> {
        self.uploads.clone()
    }

    fn file_probe(&self) -> Arc<dyn FileProbe> {
        Arc::new(RealFiles)
    }
}

/// The generation the call was admitted under: a Stop that lands while the view is built
/// leaves a blocking thread that must not keep a lease or a hidden view.
pub(crate) struct Hold<'a> {
    pub(crate) access: &'a BrowserAgentAccess,
    pub(crate) generation: u64,
}

fn refuse_when_saturated(browser: &BrowserEnv) -> Result<(), HostError> {
    if browser.registry.saturated_by_protected() {
        return Err(HostError::Unavailable(
            "every live browser page is in use by an agent".into(),
        ));
    }
    Ok(())
}

fn superseded() -> HostError {
    HostError::Unavailable("the user stopped the agent".into())
}

#[cfg(test)]
pub(crate) fn make_live(
    browser: &BrowserEnv,
    db: &SharedDb,
    leases: &LeaseBook,
    data_dir: Option<PathBuf>,
    session: &str,
    tab: &str,
    url: &str,
) -> Result<(), HostError> {
    make_live_under(browser, db, leases, None, data_dir, session, tab, url)
}

/// Idempotent. The lease comes first so a tab that is not displayed lays out parked instead of
/// hidden; a tab the registry has never built is created from the mirror, and a creation that a
/// frontend reset or a Stop overtook is closed again.
#[allow(clippy::too_many_arguments)]
pub(crate) fn make_live_under(
    browser: &BrowserEnv,
    db: &SharedDb,
    leases: &LeaseBook,
    hold: Option<&Hold<'_>>,
    data_dir: Option<PathBuf>,
    session: &str,
    tab: &str,
    url: &str,
) -> Result<(), HostError> {
    let registry = &browser.registry;
    let epoch = registry.epoch();
    let added = Cell::new(false);
    let take = || match hold {
        Some(hold) => hold_while_current(
            hold.access,
            session,
            tab,
            hold.generation,
            || {
                let did = leases.hold(browser, tab);
                added.set(did);
                did
            },
            || leases.release(browser, tab),
        ),
        None => {
            added.set(leases.hold(browser, tab));
            true
        }
    };
    match registry.state(tab) {
        Some(EntryState::Live) => {
            if take() {
                Ok(())
            } else {
                Err(superseded())
            }
        }
        Some(EntryState::Pending) => {
            let deadline = std::time::Instant::now() + PENDING_WAIT;
            while registry.state(tab) == Some(EntryState::Pending) {
                if std::time::Instant::now() >= deadline {
                    return Err(HostError::Unavailable(
                        "the tab is still being created".into(),
                    ));
                }
                std::thread::sleep(COMMIT_POLL);
            }
            if take() { Ok(()) } else { Err(superseded()) }
        }
        Some(EntryState::Dormant) => {
            refuse_when_saturated(browser)?;
            if !take() {
                return Err(superseded());
            }
            recreate(browser, tab).map_err(|e| {
                if added.get() {
                    leases.release(browser, tab);
                }
                HostError::Unavailable(e)
            })
        }
        Some(EntryState::Closing) => Err(HostError::Unavailable("the tab is closing".into())),
        Some(EntryState::Placeholder) | None => {
            if hold.is_some_and(|hold| !is_current(hold.access, session, hold.generation)) {
                return Err(superseded());
            }
            refuse_when_saturated(browser)?;
            let request = OpenRequest {
                session_id: session.to_string(),
                tab_id: tab.to_string(),
                url: url.to_string(),
                rect: DEFAULT_RECT,
                visible: false,
                seq: 0,
            };
            open_tab(browser, db, data_dir, request).map_err(HostError::Unavailable)?;
            let kept = take();
            settle_new_view(
                browser,
                leases,
                tab,
                kept,
                added.get(),
                registry.epoch() != epoch,
            )?;
            Ok(())
        }
    }
}

/// A view this call built is closed again only when the call that added its lease is the one
/// being undone: a superseded call that added nothing leaves the view to the newer call that
/// holds it.
pub(crate) fn settle_new_view(
    browser: &BrowserEnv,
    leases: &LeaseBook,
    tab: &str,
    kept: bool,
    added: bool,
    reset: bool,
) -> Result<(), HostError> {
    if kept && !reset {
        return Ok(());
    }
    if kept && added {
        leases.release(browser, tab);
    }
    if (reset || added)
        && let Err(err) = close_tab(browser, tab)
    {
        tracing::warn!("closing the superseded tab {tab} failed: {err}");
    }
    Err(if kept {
        HostError::Unavailable("the browser was reset while the tab was being created".into())
    } else {
        superseded()
    })
}
