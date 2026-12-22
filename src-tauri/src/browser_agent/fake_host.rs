use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use async_trait::async_trait;
use serde_json::{Value, json};
use url::Url;

use super::access::Clock;
use super::host::{BrowserAgentHost, EngineCall, EngineValue, HostError, PageInfo};
use super::shared::{BrowserAgentShared, state_payload};
use super::tabs::{MirrorTab, Render};
use crate::browser_webview::host::{EventEmitter, HistoryAction};
use crate::browser_webview::registry::LoadState;
use crate::config::AgentControlConfig;
use crate::ctl::cancel::CancelToken;
use crate::ctl::fake_host::TestEnv;
use crate::mcp::{CallerInfo, DaemonContext, JsonRpcRequest, JsonRpcResponse};

pub(crate) const HANGS: Duration = Duration::from_secs(3600);

pub(crate) fn tokio_now() -> Instant {
    tokio::time::Instant::now().into_std()
}

pub(crate) struct ManualClock {
    base: Instant,
    offset: Mutex<Duration>,
}

impl ManualClock {
    pub(crate) fn new() -> Arc<Self> {
        Arc::new(Self {
            base: Instant::now(),
            offset: Mutex::new(Duration::ZERO),
        })
    }

    pub(crate) fn advance(&self, by: Duration) {
        *self.offset.lock().unwrap() += by;
    }

    pub(crate) fn now_for_test(&self) -> Instant {
        self.now()
    }
}

impl Clock for ManualClock {
    fn now(&self) -> Instant {
        self.base + *self.offset.lock().unwrap()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Recorded {
    Navigate {
        tab: String,
        url: String,
    },
    History {
        tab: String,
        action: HistoryAction,
    },
    TabOpen {
        session: String,
        url: String,
    },
    TabClose {
        session: String,
        tab: String,
    },
    EnsureLive {
        tab: String,
    },
    HoldLease {
        session: String,
        tab: String,
    },
    ReleaseLease {
        session: String,
        tab: String,
    },
    Engine {
        tab: String,
        body: String,
        args: Value,
    },
    Revoke {
        session: String,
    },
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum Load {
    Immediate,
    After(Duration),
    Fragment,
    CommitOnly,
    Never,
}

pub(crate) struct ScriptedCall {
    pub delay: Duration,
    pub effect: Option<Box<dyn FnOnce() + Send>>,
    pub result: Result<EngineValue, HostError>,
}

impl ScriptedCall {
    pub(crate) fn json(text: &str) -> Self {
        Self {
            delay: Duration::ZERO,
            effect: None,
            result: Ok(EngineValue::Json(text.to_string())),
        }
    }

    pub(crate) fn fail(error: HostError) -> Self {
        Self {
            delay: Duration::ZERO,
            effect: None,
            result: Err(error),
        }
    }

    pub(crate) fn hangs() -> Self {
        Self {
            delay: HANGS,
            ..Self::json("{\"ok\":true}")
        }
    }

    pub(crate) fn after(mut self, delay: Duration) -> Self {
        self.delay = delay;
        self
    }

    pub(crate) fn with_effect(mut self, effect: impl FnOnce() + Send + 'static) -> Self {
        self.effect = Some(Box::new(effect));
        self
    }
}

struct State {
    loads: HashMap<String, LoadState>,
    pages: HashMap<String, PageInfo>,
    live: HashSet<String>,
    log: Vec<Recorded>,
    script: VecDeque<ScriptedCall>,
    crash: HashMap<String, u64>,
    held: HashSet<(String, String)>,
    emitted: Vec<Value>,
    chord_registers: usize,
    chord_unregisters: usize,
    ensure_live_error: Option<String>,
    window_inactive: bool,
    wayland: bool,
    next_tab: u32,
    load: Load,
    loaded_title: String,
    history_urls: VecDeque<String>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            loads: HashMap::new(),
            pages: HashMap::new(),
            live: HashSet::new(),
            log: Vec::new(),
            script: VecDeque::new(),
            crash: HashMap::new(),
            held: HashSet::new(),
            emitted: Vec::new(),
            chord_registers: 0,
            chord_unregisters: 0,
            ensure_live_error: None,
            window_inactive: false,
            wayland: false,
            next_tab: 10,
            load: Load::Immediate,
            loaded_title: "Loaded page".to_string(),
            history_urls: VecDeque::new(),
        }
    }
}

fn finish_load(state: &Mutex<State>, tab: &str, url: Option<&str>) {
    let mut s = state.lock().unwrap();
    let title = s.loaded_title.clone();
    let load = s.loads.entry(tab.to_string()).or_insert(LoadState {
        loading: false,
        load_seq: 0,
        commit_seq: 0,
        url_seq: 0,
    });
    load.commit_seq += 1;
    load.load_seq += 1;
    load.url_seq += 1;
    load.loading = false;
    if let Some(url) = url {
        s.pages.insert(
            tab.to_string(),
            PageInfo {
                url: url.to_string(),
                title,
            },
        );
    }
}

fn bump(state: &Mutex<State>, tab: &str, update: impl FnOnce(&mut LoadState)) {
    let mut s = state.lock().unwrap();
    let load = s.loads.entry(tab.to_string()).or_insert(LoadState {
        loading: false,
        load_seq: 0,
        commit_seq: 0,
        url_seq: 0,
    });
    update(load);
}

fn set_url(state: &Mutex<State>, tab: &str, url: &str) {
    let mut s = state.lock().unwrap();
    let title = s
        .pages
        .get(tab)
        .map(|p| p.title.clone())
        .unwrap_or_default();
    s.pages.insert(
        tab.to_string(),
        PageInfo {
            url: url.to_string(),
            title,
        },
    );
}

pub(crate) struct FakeBrowserAgentHost {
    shared: Arc<BrowserAgentShared>,
    state: Arc<Mutex<State>>,
}

impl FakeBrowserAgentHost {
    pub(crate) fn new() -> Arc<Self> {
        Arc::new(Self {
            shared: Arc::new(BrowserAgentShared::new()),
            state: Arc::new(Mutex::new(State::default())),
        })
    }

    pub(crate) fn shared_arc(&self) -> Arc<BrowserAgentShared> {
        self.shared.clone()
    }

    pub(crate) fn add_tab(&self, session: &str, tab: &str, url: &str, title: &str, active: bool) {
        {
            let mut s = self.state.lock().unwrap();
            s.live.insert(tab.to_string());
            s.pages.insert(
                tab.to_string(),
                PageInfo {
                    url: url.to_string(),
                    title: title.to_string(),
                },
            );
            s.loads.insert(
                tab.to_string(),
                LoadState {
                    loading: false,
                    load_seq: 1,
                    commit_seq: 1,
                    url_seq: 1,
                },
            );
        }
        let mut mirror = self.shared.mirror(session);
        mirror.tabs.push(MirrorTab {
            tab_id: tab.to_string(),
            url: url.to_string(),
            title: title.to_string(),
            render: Render::Webview,
        });
        if active {
            mirror.active_tab_id = Some(tab.to_string());
        }
        self.shared.set_mirror(session, mirror);
    }

    pub(crate) fn set_iframe(&self, session: &str, tab: &str) {
        let mut mirror = self.shared.mirror(session);
        for entry in &mut mirror.tabs {
            if entry.tab_id == tab {
                entry.render = Render::Iframe;
            }
        }
        self.shared.set_mirror(session, mirror);
    }

    pub(crate) fn script(&self, call: ScriptedCall) {
        self.state.lock().unwrap().script.push_back(call);
    }

    pub(crate) fn set_load(&self, load: Load) {
        self.state.lock().unwrap().load = load;
    }

    pub(crate) fn set_loaded_title(&self, title: &str) {
        self.state.lock().unwrap().loaded_title = title.to_string();
    }

    pub(crate) fn script_history_urls(&self, urls: &[&str]) {
        self.state
            .lock()
            .unwrap()
            .history_urls
            .extend(urls.iter().map(|url| url.to_string()));
    }

    pub(crate) fn set_window_inactive(&self) {
        self.state.lock().unwrap().window_inactive = true;
    }

    pub(crate) fn set_wayland(&self) {
        self.state.lock().unwrap().wayland = true;
    }

    pub(crate) fn fail_ensure_live(&self, message: &str) {
        self.state.lock().unwrap().ensure_live_error = Some(message.to_string());
    }

    pub(crate) fn bump_crash(&self, tab: &str) {
        *self
            .state
            .lock()
            .unwrap()
            .crash
            .entry(tab.to_string())
            .or_default() += 1;
    }

    pub(crate) fn bump_load(&self, tab: &str) {
        finish_load(&self.state, tab, None);
    }

    pub(crate) fn close_tab_after(&self, tab: &str, after: Duration) {
        let state = self.state.clone();
        let tab = tab.to_string();
        tokio::spawn(async move {
            tokio::time::sleep(after).await;
            state.lock().unwrap().live.remove(&tab);
        });
    }

    pub(crate) fn log(&self) -> Vec<Recorded> {
        self.state.lock().unwrap().log.clone()
    }

    pub(crate) fn engine_calls(&self) -> Vec<(String, EngineCall)> {
        self.state
            .lock()
            .unwrap()
            .log
            .iter()
            .filter_map(|entry| match entry {
                Recorded::Engine { tab, body, args } => Some((
                    tab.clone(),
                    EngineCall {
                        body: body.clone(),
                        args: args.clone(),
                        world: None,
                    },
                )),
                _ => None,
            })
            .collect()
    }

    pub(crate) fn emitted_states(&self) -> Vec<Value> {
        self.state.lock().unwrap().emitted.clone()
    }

    pub(crate) fn chord_registers(&self) -> usize {
        self.state.lock().unwrap().chord_registers
    }

    pub(crate) fn chord_unregisters(&self) -> usize {
        self.state.lock().unwrap().chord_unregisters
    }

    pub(crate) fn held_leases(&self) -> Vec<(String, String)> {
        let mut held: Vec<_> = self.state.lock().unwrap().held.iter().cloned().collect();
        held.sort();
        held
    }

    pub(crate) fn revoked(&self) -> Vec<String> {
        self.state
            .lock()
            .unwrap()
            .log
            .iter()
            .filter_map(|entry| match entry {
                Recorded::Revoke { session } => Some(session.clone()),
                _ => None,
            })
            .collect()
    }

    fn apply_load(&self, tab: &str, url: &str) {
        let load = self.state.lock().unwrap().load;
        match load {
            Load::Immediate => finish_load(&self.state, tab, Some(url)),
            Load::After(delay) => {
                let state = self.state.clone();
                let (tab, url) = (tab.to_string(), url.to_string());
                tokio::spawn(async move {
                    tokio::time::sleep(delay).await;
                    finish_load(&state, &tab, Some(&url));
                });
            }
            Load::Fragment => {
                set_url(&self.state, tab, url);
                bump(&self.state, tab, |load| load.url_seq += 1);
            }
            Load::CommitOnly => {
                set_url(&self.state, tab, url);
                bump(&self.state, tab, |load| {
                    load.commit_seq += 1;
                    load.url_seq += 1;
                    load.loading = true;
                });
            }
            Load::Never => {}
        }
    }
}

#[async_trait]
impl BrowserAgentHost for FakeBrowserAgentHost {
    fn shared(&self) -> &BrowserAgentShared {
        &self.shared
    }

    fn set_on(&self, session: &str, enabled: bool) {
        if enabled {
            self.shared.access.grant(session);
        } else {
            self.revoke(session);
        }
    }

    fn revoke(&self, session: &str) {
        let report = self.shared.access.revoke(session);
        self.state.lock().unwrap().log.push(Recorded::Revoke {
            session: session.to_string(),
        });
        for (owner, tab) in report.release {
            self.release_lease(&owner, &tab);
        }
    }

    fn tab_exists(&self, tab: &str) -> bool {
        self.state.lock().unwrap().live.contains(tab)
    }

    fn window_active(&self) -> bool {
        !self.state.lock().unwrap().window_inactive
    }

    fn minimized_state_reported(&self) -> bool {
        !self.state.lock().unwrap().wayland
    }

    fn app_origin_blocked(&self, url: &Url) -> bool {
        url.host_str() == Some("localhost") && url.port() == Some(1420)
    }

    fn load_state(&self, tab: &str) -> Option<LoadState> {
        self.state.lock().unwrap().loads.get(tab).copied()
    }

    fn page_info(&self, tab: &str) -> Option<PageInfo> {
        self.state.lock().unwrap().pages.get(tab).cloned()
    }

    fn crash_seq(&self, tab: &str) -> u64 {
        self.state
            .lock()
            .unwrap()
            .crash
            .get(tab)
            .copied()
            .unwrap_or(0)
    }

    async fn navigate(&self, tab: &str, url: &str) -> Result<(), HostError> {
        self.state.lock().unwrap().log.push(Recorded::Navigate {
            tab: tab.to_string(),
            url: url.to_string(),
        });
        self.apply_load(tab, url);
        Ok(())
    }

    async fn history(&self, tab: &str, action: HistoryAction) -> Result<(), HostError> {
        let url = {
            let mut s = self.state.lock().unwrap();
            s.log.push(Recorded::History {
                tab: tab.to_string(),
                action,
            });
            s.history_urls
                .pop_front()
                .or_else(|| s.pages.get(tab).map(|p| p.url.clone()))
        };
        if let Some(url) = url {
            self.apply_load(tab, &url);
        }
        Ok(())
    }

    async fn tab_open(&self, session: &str, url: &str) -> Result<String, HostError> {
        let tab = {
            let mut s = self.state.lock().unwrap();
            s.log.push(Recorded::TabOpen {
                session: session.to_string(),
                url: url.to_string(),
            });
            let tab = format!("bt-{}", s.next_tab);
            s.next_tab += 1;
            s.live.insert(tab.clone());
            tab
        };
        // The store makes the first tab of a session active and leaves the user's tab alone otherwise.
        let mut mirror = self.shared.mirror(session);
        if mirror.active_tab_id.is_none() {
            mirror.active_tab_id = Some(tab.clone());
        }
        mirror.tabs.push(MirrorTab {
            tab_id: tab.clone(),
            url: url.to_string(),
            title: String::new(),
            render: Render::Webview,
        });
        self.shared.set_mirror(session, mirror);
        self.apply_load(&tab, url);
        Ok(tab)
    }

    async fn tab_close(&self, session: &str, tab: &str) -> Result<(), HostError> {
        {
            let mut s = self.state.lock().unwrap();
            s.log.push(Recorded::TabClose {
                session: session.to_string(),
                tab: tab.to_string(),
            });
            s.live.remove(tab);
        }
        let mut mirror = self.shared.mirror(session);
        mirror.tabs.retain(|entry| entry.tab_id != tab);
        if mirror.active_tab_id.as_deref() == Some(tab) {
            mirror.active_tab_id = mirror.tabs.first().map(|entry| entry.tab_id.clone());
        }
        self.shared.set_mirror(session, mirror);
        self.shared.forget_tab(session, tab);
        Ok(())
    }

    async fn ensure_live(&self, _session: &str, tab: &str) -> Result<(), HostError> {
        let mut s = self.state.lock().unwrap();
        s.log.push(Recorded::EnsureLive {
            tab: tab.to_string(),
        });
        if let Some(message) = s.ensure_live_error.clone() {
            return Err(HostError::Unavailable(message));
        }
        s.live.insert(tab.to_string());
        Ok(())
    }

    fn hold_lease(&self, session: &str, tab: &str) {
        let mut s = self.state.lock().unwrap();
        s.log.push(Recorded::HoldLease {
            session: session.to_string(),
            tab: tab.to_string(),
        });
        s.held.insert((session.to_string(), tab.to_string()));
    }

    fn release_lease(&self, session: &str, tab: &str) {
        let mut s = self.state.lock().unwrap();
        s.log.push(Recorded::ReleaseLease {
            session: session.to_string(),
            tab: tab.to_string(),
        });
        s.held.remove(&(session.to_string(), tab.to_string()));
    }

    fn chord_register(&self) {
        self.state.lock().unwrap().chord_registers += 1;
    }

    fn chord_unregister(&self) {
        self.state.lock().unwrap().chord_unregisters += 1;
    }

    fn emit_state(&self, session: &str) {
        let payload = state_payload(&self.shared, session, self.shared.access.now());
        self.state.lock().unwrap().emitted.push(payload);
    }

    async fn call_async(&self, tab: &str, call: EngineCall) -> Result<EngineValue, HostError> {
        let scripted = {
            let mut s = self.state.lock().unwrap();
            s.log.push(Recorded::Engine {
                tab: tab.to_string(),
                body: call.body.clone(),
                args: call.args.clone(),
            });
            s.script.pop_front()
        };
        let scripted = scripted.unwrap_or_else(|| ScriptedCall::json("{\"ok\":true}"));
        if let Some(effect) = scripted.effect {
            effect();
        }
        if !scripted.delay.is_zero() {
            tokio::time::sleep(scripted.delay).await;
        }
        scripted.result
    }
}

pub(crate) struct Reply {
    pub is_error: bool,
    pub body: Value,
    pub content: Vec<Value>,
}

impl Reply {
    pub(crate) fn of(response: JsonRpcResponse) -> Self {
        let result = response.result.unwrap_or_else(|| {
            panic!(
                "expected a tool result, got the JSON-RPC error {:?}",
                response.error
            )
        });
        let content = result["content"].as_array().cloned().unwrap_or_default();
        let text = content
            .first()
            .and_then(|item| item["text"].as_str())
            .unwrap_or("null");
        Self {
            is_error: result["isError"].as_bool().unwrap_or(false),
            body: serde_json::from_str(text).unwrap_or(Value::Null),
            content,
        }
    }

    pub(crate) fn reason(&self) -> &str {
        self.body["error"]["reason"].as_str().unwrap_or("")
    }

    pub(crate) fn message(&self) -> &str {
        self.body["error"]["message"].as_str().unwrap_or("")
    }

    pub(crate) fn hint(&self) -> &str {
        self.body["error"]["hint"].as_str().unwrap_or("")
    }
}

pub(crate) struct Rig {
    pub env: TestEnv,
    pub fake: Arc<FakeBrowserAgentHost>,
    pub ctx: DaemonContext,
}

pub(crate) const HOME_URL: &str = "http://localhost:8765/";

#[derive(Default)]
pub(crate) struct RecordingEmitter {
    events: Mutex<Vec<(String, String, Value)>>,
}

impl RecordingEmitter {
    pub(crate) fn events_named(&self, event: &str) -> Vec<Value> {
        self.events
            .lock()
            .unwrap()
            .iter()
            .filter(|(_, name, _)| name == event)
            .map(|(_, _, payload)| payload.clone())
            .collect()
    }
}

impl EventEmitter for RecordingEmitter {
    fn emit_to(&self, target: &str, event: &str, payload: Value) {
        self.events
            .lock()
            .unwrap()
            .push((target.to_string(), event.to_string(), payload));
    }
}

/// Session `s1` is off and has no tab.
pub(crate) fn rig() -> Rig {
    rig_with(AgentControlConfig {
        enabled: true,
        free_mode: false,
    })
}

pub(crate) fn rig_with(control: AgentControlConfig) -> Rig {
    let env = TestEnv::new(control);
    let fake = FakeBrowserAgentHost::new();
    let ctx = DaemonContext {
        ctl: env.ctx.ctl.clone().with_browser(fake.clone()),
        ..env.ctx.clone()
    };
    Rig { env, fake, ctx }
}

/// Session `s1` has the permission and the user views the tab `bt-1`.
pub(crate) fn rig_on() -> Rig {
    let rig = rig();
    rig.fake.set_on("s1", true);
    rig.fake.add_tab("s1", "bt-1", HOME_URL, "Home", true);
    rig
}

fn request(name: &str, args: Value) -> JsonRpcRequest {
    JsonRpcRequest {
        id: Some(json!(1)),
        method: "tools/call".into(),
        params: json!({"name": name, "arguments": args}),
    }
}

impl Rig {
    pub(crate) async fn dispatch(
        &self,
        identity: Option<&str>,
        enabled: bool,
        name: &str,
        args: Value,
    ) -> JsonRpcResponse {
        crate::mcp::dispatch(&self.ctx, identity, enabled, &request(name, args)).await
    }

    pub(crate) async fn tool(&self, name: &str, args: Value) -> Reply {
        Reply::of(self.dispatch(Some("s1"), true, name, args).await)
    }

    pub(crate) async fn tool_as(&self, session: &str, name: &str, args: Value) -> Reply {
        Reply::of(self.dispatch(Some(session), true, name, args).await)
    }

    pub(crate) async fn tool_cancellable(
        &self,
        name: &str,
        args: Value,
        cancel: CancelToken,
    ) -> Reply {
        let caller = CallerInfo::new(Some("s1".into()), "api-fix", None);
        Reply::of(
            crate::mcp::browser_tools::call(
                Some(json!(1)),
                &self.ctx,
                Some("s1"),
                &caller,
                name,
                &args,
                cancel,
            )
            .await,
        )
    }
}

pub(crate) fn snapshot_raw() -> String {
    json!({
        "ok": true,
        "nodes": [
            {"ref": "e1", "role": "textbox", "name": "Name"},
            {"ref": "e2", "role": "button", "name": "Submit"},
        ],
        "text": "Order 4411 shipped",
        "truncated": false,
    })
    .to_string()
}
