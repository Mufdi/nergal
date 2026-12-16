use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use serde_json::{Value, json};
use tauri::{AppHandle, Emitter};
use url::Url;

use super::host::{BrowserAgentHost, EngineCall, EngineValue, HostError, PageInfo};
use super::shared::{BrowserAgentShared, state_payload};
use super::stop;
use crate::browser_webview::commands::{BrowserEnv, env_from, history_action, navigate_tab};
use crate::browser_webview::host::HistoryAction;
use crate::browser_webview::registry::LoadState;
use crate::ctl::host::CtlHost;

const FRONTEND_WAIT: Duration = Duration::from_secs(10);
const TICK: Duration = Duration::from_millis(300);
const ENGINE_PENDING: &str =
    "the page engine of the agent browser tools is not wired in this build";

pub struct AppBrowserAgentHost {
    app: AppHandle,
    shared: Arc<BrowserAgentShared>,
    frontend: Arc<dyn CtlHost>,
}

impl AppBrowserAgentHost {
    pub fn new(
        app: AppHandle,
        shared: Arc<BrowserAgentShared>,
        frontend: Arc<dyn CtlHost>,
    ) -> Self {
        Self {
            app,
            shared,
            frontend,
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
                    stop::apply_tick(&*host, host.shared.access.now());
                    if !host.shared.access.has_pending() {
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
        let url = self.env().ok()?.registry.current_url(tab)?;
        let title = self
            .shared
            .session_of_tab(tab)
            .map(|session| self.shared.mirror(&session))
            .and_then(|mirror| {
                mirror
                    .tabs
                    .into_iter()
                    .find(|candidate| candidate.tab_id == tab)
            })
            .map(|candidate| candidate.title)
            .unwrap_or_default();
        Some(PageInfo { url, title })
    }

    fn crash_seq(&self, tab: &str) -> u64 {
        self.env()
            .map_or(0, |env| u64::from(env.registry.is_crashed(tab)))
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

    async fn ensure_live(&self, _session: &str, _tab: &str) -> Result<(), HostError> {
        Err(HostError::Unavailable(ENGINE_PENDING.into()))
    }

    fn hold_lease(&self, _session: &str, tab: &str) {
        if let Ok(env) = self.env() {
            env.registry.set_agent_leases(tab, 1);
        }
    }

    fn release_lease(&self, _session: &str, tab: &str) {
        if let Ok(env) = self.env() {
            env.registry.set_agent_leases(tab, 0);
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

    async fn call_async(&self, _tab: &str, _call: EngineCall) -> Result<EngineValue, HostError> {
        Err(HostError::Unavailable(ENGINE_PENDING.into()))
    }
}
