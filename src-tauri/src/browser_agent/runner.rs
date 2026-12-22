use std::future::Future;
use std::io;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};
use tokio::sync::{OwnedMutexGuard, watch};
use tokio::time::{Instant, sleep, timeout};

use super::access::ActionGuard;
use super::calls::{console_call, runtime_call};
use super::dialogs::{DialogAnswer, DialogKind, dismiss_if_held, needs_page};
use super::error::ToolError;
use super::host::{BrowserAgentHost, EngineCall, EngineValue, HostError};
use super::screenshot::{CssRect, cut_dimension, plan_output_sized, render};
use super::shape::{
    fit_result, page_title, page_url, shape_console, shape_evaluate, shape_snapshot,
};
use super::shared::{BrowserAgentShared, MAX_AGENT_TABS};
use super::stop::on_action_start;
use super::tabs::{resolve_target, switch_target, tabs_list};
use super::tools::{bool_arg, parse_navigation_url, string_arg, validate};
use super::uploads::{
    CHOOSER_WAIT, FALLBACK_MAX_BYTES, FileProbe, MAX_FILE_BYTES, SESSION_COPY_BUDGET, SessionEpoch,
    StagedInput, UploadStore, fallback_plan, is_pseudo_fs_error, validate_paths,
};
use crate::browser_webview::host::HistoryAction;
use crate::browser_webview::registry::LoadState;
use crate::ctl::cancel::CancelToken;

const LOCK_WAIT: Duration = Duration::from_secs(5);
const ACTION_TIMEOUT: Duration = Duration::from_secs(10);
const NAVIGATE_TIMEOUT: Duration = Duration::from_secs(20);
const COMMIT_WAIT: Duration = Duration::from_secs(5);
const POPUP_WAIT: Duration = Duration::from_secs(1);
const ORPHAN_WAIT: Duration = Duration::from_secs(12);
const POLL: Duration = Duration::from_millis(50);
const SAME_DOCUMENT_SETTLE: Duration = Duration::from_millis(250);
const WAIT_POLL: Duration = Duration::from_millis(250);
const TAB_POLL: Duration = Duration::from_millis(200);
const DEFAULT_WAIT_MS: u64 = 10_000;
const DEFAULT_EVALUATE_MS: u64 = 10_000;
const ENGINE_SLACK: Duration = Duration::from_secs(2);
const CRASH_GRACE: Duration = Duration::from_millis(250);
const SNAPSHOT_TIMEOUT: Duration = Duration::from_secs(15);
const NATIVE_DIALOG_HINT: &str = "a native page dialog may be waiting for the user";

pub const MINIMIZED_HINT: &str = "The Nergal window is minimized or hidden; restore it.";

const NO_LOAD: LoadState = LoadState {
    loading: false,
    load_seq: 0,
    commit_seq: 0,
    url_seq: 0,
};

#[derive(Debug, Clone, PartialEq)]
pub struct ImagePart {
    pub mime: String,
    pub data_b64: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ToolOutput {
    pub json: Value,
    pub image: Option<ImagePart>,
}

impl ToolOutput {
    fn of(json: Value) -> Self {
        Self { json, image: None }
    }
}

/// One tool call: permission, per-session lock, validation, target tab, the action and its
/// timeouts. Every await ends early on Stop (the generation watch) and on `cancel`.
pub async fn run_tool(
    host: &dyn BrowserAgentHost,
    session: &str,
    name: &str,
    args: &Value,
    cancel: &mut CancelToken,
) -> Result<ToolOutput, ToolError> {
    let admission = host
        .access()
        .admit(session)
        .ok_or_else(ToolError::browser_access_disabled)?;
    validate(name, args)?;
    let mut run = Run {
        host,
        session,
        generation: admission.generation,
        rx: admission.rx,
        cancel,
        tab: None,
    };
    let lock = host.shared().session_lock(session);
    let _held = run.lock(lock).await?;
    let outcome = run.dispatch(name, args).await;
    host.shared().kick();
    outcome
}

struct Run<'a> {
    host: &'a dyn BrowserAgentHost,
    session: &'a str,
    generation: u64,
    rx: watch::Receiver<u64>,
    cancel: &'a mut CancelToken,
    tab: Option<String>,
}

/// What an engine call came back with: its value, or the dialog the page raised while the call
/// was running, which blocks the page's script thread until somebody answers it.
enum Engine {
    Value(EngineValue),
    Dialog,
}

#[derive(Clone)]
enum Call {
    Raw(EngineCall),
    Evaluate(String),
}

impl From<EngineCall> for Call {
    fn from(call: EngineCall) -> Self {
        Self::Raw(call)
    }
}

fn tab_closed() -> ToolError {
    ToolError::browser_unavailable("the tab was closed")
}

fn live_error(error: HostError) -> ToolError {
    match error {
        HostError::Unavailable(message) => ToolError::browser_unavailable(message)
            .with_hint("close a tab you no longer need, then call again"),
        HostError::Engine(message) => ToolError::browser_unavailable(message),
        other => host_error(other),
    }
}

fn nav_error(error: HostError) -> ToolError {
    match error {
        HostError::Unavailable(message) | HostError::Engine(message) => {
            ToolError::browser_unavailable(message)
        }
        other => host_error(other),
    }
}

fn host_error(error: HostError) -> ToolError {
    match error {
        HostError::NoRuntime => ToolError::page_unresponsive("the page has no runtime yet"),
        HostError::DocumentGone => {
            ToolError::page_unresponsive("the page navigated during the action")
        }
        HostError::Engine(message) => ToolError::script_error(message),
        HostError::Unavailable(message) => ToolError::browser_unavailable(message),
    }
}

fn is_no_runtime(text: &str) -> bool {
    serde_json::from_str::<Value>(text)
        .is_ok_and(|value| value["ok"] == false && value["error"] == "no_runtime")
}

fn runtime_value(value: EngineValue) -> Result<Value, ToolError> {
    let EngineValue::Json(text) = value else {
        return Err(ToolError::script_error("the page runtime returned nothing"));
    };
    let parsed: Value = serde_json::from_str(&text)
        .map_err(|_| ToolError::script_error("the page runtime returned invalid JSON"))?;
    if parsed["ok"] == true {
        return Ok(parsed);
    }
    let (reason, message) = match &parsed["error"] {
        Value::String(reason) => (reason.as_str(), parsed["message"].as_str()),
        Value::Object(error) => (
            error.get("reason").and_then(Value::as_str).unwrap_or(""),
            error.get("message").and_then(Value::as_str),
        ),
        _ => ("", None),
    };
    let message = message.unwrap_or(reason).to_string();
    Err(match reason {
        "stale_ref" => ToolError::stale_ref(message)
            .with_hint("take a new browser_snapshot: refs live as long as their document"),
        "not_actionable" => ToolError::not_actionable(message),
        "invalid_args" => ToolError::invalid_args(message),
        "no_file_chooser" => ToolError::no_file_chooser(message),
        "no_runtime" => ToolError::page_unresponsive("the page has no runtime yet"),
        _ => ToolError::script_error(if message.is_empty() {
            "the page runtime failed".to_string()
        } else {
            message
        }),
    })
}

fn engine_text(value: EngineValue) -> Result<String, ToolError> {
    match value {
        EngineValue::Json(text) => Ok(text),
        EngineValue::Undefined => Err(ToolError::script_error("the page runtime returned nothing")),
    }
}

impl<'a> Run<'a> {
    async fn stopped(&mut self) -> ToolError {
        loop {
            tokio::select! {
                changed = self.rx.changed() => {
                    if changed.is_err()
                        || *self.rx.borrow() != self.generation
                        || !self.host.is_on(self.session)
                    {
                        return ToolError::stopped("the user stopped the agent")
                            .with_hint("the browser permission is off; the user turns it on again");
                    }
                }
                () = self.cancel.cancelled() => {
                    return ToolError::stopped("the call was cancelled by the client");
                }
            }
        }
    }

    async fn guard<T>(&mut self, work: impl Future<Output = T>) -> Result<T, ToolError> {
        let host = self.host;
        let watched = self.tab.clone();
        // Callers that loop on a short sleep recreate the poller below before it ever fires.
        if let Some(tab) = watched.as_deref()
            && !host.tab_exists(tab)
        {
            return Err(tab_closed());
        }
        let closed = async move {
            match watched {
                Some(tab) => loop {
                    sleep(TAB_POLL).await;
                    if !host.tab_exists(&tab) {
                        break;
                    }
                },
                None => std::future::pending::<()>().await,
            }
        };
        tokio::select! {
            biased;
            error = self.stopped() => Err(error),
            () = closed => Err(tab_closed()),
            out = work => Ok(out),
        }
    }

    async fn lock(
        &mut self,
        lock: Arc<tokio::sync::Mutex<()>>,
    ) -> Result<OwnedMutexGuard<()>, ToolError> {
        let acquired = self.guard(timeout(LOCK_WAIT, lock.lock_owned())).await?;
        let held = acquired.map_err(|_| {
            ToolError::busy("another browser action of this session is still running")
                .with_hint("wait for it to finish, then call again")
        })?;
        if *self.rx.borrow() != self.generation {
            return Err(ToolError::stopped("the user stopped the agent"));
        }
        if !self.host.is_on(self.session) {
            return Err(ToolError::browser_access_disabled());
        }
        Ok(held)
    }

    fn begin(&self, tab: Option<&str>) -> ActionGuard<'a> {
        let host = self.host;
        host.shared().clear_popup(self.session);
        let guard = host.access().begin(self.session, tab);
        on_action_start(host, host.access().now());
        host.emit_state(self.session);
        host.shared().kick();
        guard
    }

    fn check_window(&self) -> Result<(), ToolError> {
        if self.host.window_active() {
            return Ok(());
        }
        Err(
            ToolError::browser_unavailable("the Nergal window is minimized or hidden")
                .with_hint(MINIMIZED_HINT),
        )
    }

    fn target_tab(&self) -> Result<String, ToolError> {
        let mirror = self.host.view(self.session);
        let agent = self.host.shared().agent_tabs(self.session);
        Ok(resolve_target(&mirror, &agent)?.tab_id)
    }

    async fn dispatch(&mut self, name: &str, args: &Value) -> Result<ToolOutput, ToolError> {
        if needs_page(name) && !is_plain_sleep(name, args) {
            self.check_window()?;
            let tab = self.target_tab()?;
            self.refuse_while_dialog_open(&tab)?;
        }
        match name {
            "browser_screenshot" => self.screenshot(args).await,
            "browser_upload" => self.upload(args).await,
            "browser_dialog" => self.dialog(args).await.map(ToolOutput::of),
            _ => self.value_tool(name, args).await.map(ToolOutput::of),
        }
    }

    async fn value_tool(&mut self, name: &str, args: &Value) -> Result<Value, ToolError> {
        match name {
            "browser_tabs" => self.tabs(args).await,
            "browser_navigate" => self.navigate(args).await,
            "browser_history" => self.history(args).await,
            "browser_wait" => self.wait(args).await,
            "browser_evaluate" => self.evaluate(args).await,
            "browser_console" => self.console(args).await,
            _ => self.runtime_tool(name, args).await,
        }
    }

    async fn prepare_tab(&mut self, tab: &str) -> Result<(), ToolError> {
        let host = self.host;
        self.guard(host.ensure_live(self.session, tab))
            .await?
            .map_err(live_error)?;
        host.hold_lease(self.session, tab);
        if !host
            .access()
            .confirm_lease(self.session, tab, self.generation)
        {
            host.release_lease(self.session, tab);
            return Err(ToolError::stopped("the user stopped the agent"));
        }
        if !host.tab_exists(tab) {
            return Err(tab_closed());
        }
        host.shared().apply_pin(self.session, tab);
        self.tab = Some(tab.to_string());
        Ok(())
    }

    async fn ready(&mut self, tab: &str) -> Result<(), ToolError> {
        let host = self.host;
        let deadline = Instant::now() + COMMIT_WAIT;
        loop {
            if host
                .load_state(tab)
                .is_some_and(|state| state.commit_seq >= 1)
            {
                return Ok(());
            }
            if Instant::now() >= deadline {
                return Err(ToolError::page_unresponsive(
                    "the page did not commit a document within 5 seconds",
                ));
            }
            self.guard(sleep(POLL)).await?;
        }
    }

    async fn wait_next_commit(&mut self, tab: &str) -> Result<(), ToolError> {
        let host = self.host;
        let base = host.load_state(tab).map_or(0, |state| state.commit_seq);
        let deadline = Instant::now() + COMMIT_WAIT;
        loop {
            if host
                .load_state(tab)
                .is_some_and(|state| state.commit_seq > base)
            {
                return Ok(());
            }
            if Instant::now() >= deadline {
                return Err(ToolError::page_unresponsive(
                    "the page did not finish loading within 5 seconds",
                ));
            }
            self.guard(sleep(POLL)).await?;
        }
    }

    /// WebKit fails the pending call when the web process dies, but the termination signal reaches
    /// the main thread a moment later, so the crash counter is read after a short wait.
    async fn crashed_within_grace(&mut self, tab: &str, before: u64) -> Result<bool, ToolError> {
        let host = self.host;
        let deadline = Instant::now() + CRASH_GRACE;
        loop {
            if host.crash_seq(tab) > before {
                return Ok(true);
            }
            if Instant::now() >= deadline {
                return Ok(false);
            }
            self.guard(sleep(POLL)).await?;
        }
    }

    fn unresponsive(&self, tab: &str, crash_before: u64, limit: Duration) -> ToolError {
        if self.host.crash_seq(tab) > crash_before {
            return ToolError::page_unresponsive("the page crashed");
        }
        let error = ToolError::page_unresponsive(format!(
            "the page did not answer in {} seconds",
            limit.as_secs().max(1)
        ));
        let mut hints = Vec::new();
        if !self.host.minimized_state_reported() {
            hints.push(MINIMIZED_HINT);
        }
        let now = self.host.access().now();
        if self.host.shared().native_dialog_recent(tab, now) {
            hints.push(NATIVE_DIALOG_HINT);
        }
        if hints.is_empty() {
            error
        } else {
            error.with_hint(hints.join(" "))
        }
    }

    async fn engine(
        &mut self,
        tab: &str,
        call: impl Into<Call>,
        limit: Duration,
        runtime: bool,
    ) -> Result<Engine, ToolError> {
        let call = call.into();
        let host = self.host;
        let crash_before = host.crash_seq(tab);
        let mut rerun = false;
        loop {
            self.refuse_while_dialog_open(tab)?;
            let attempt = self
                .guard(timeout(limit, async {
                    let work = async {
                        match &call {
                            Call::Raw(raw) => host.call_async(tab, raw.clone()).await,
                            Call::Evaluate(code) => host.evaluate_async(tab, code).await,
                        }
                    };
                    tokio::select! {
                        biased;
                        result = work => Some(result),
                        () = host.shared().dialogs.appeared(tab) => None,
                    }
                }))
                .await?;
            let Ok(raced) = attempt else {
                return Err(self.unresponsive(tab, crash_before, limit));
            };
            let Some(result) = raced else {
                return Ok(Engine::Dialog);
            };
            let result = match result {
                Ok(EngineValue::Json(text)) if runtime && is_no_runtime(&text) => {
                    Err(HostError::NoRuntime)
                }
                other => other,
            };
            match result {
                Ok(value) => return Ok(Engine::Value(value)),
                Err(HostError::NoRuntime) if !rerun => {
                    rerun = true;
                    self.wait_next_commit(tab).await?;
                }
                // WebKit fails a pending call in more than one way when the web process dies
                // ("Unsupported result type" among them), so every engine failure waits for the
                // crash signal, not only the vanished-document text.
                Err(error @ (HostError::DocumentGone | HostError::Engine(_))) => {
                    return Err(if self.crashed_within_grace(tab, crash_before).await? {
                        ToolError::page_unresponsive("the page crashed")
                    } else {
                        host_error(error)
                    });
                }
                Err(error) => return Err(host_error(error)),
            }
        }
    }

    async fn enter_page(&mut self) -> Result<(String, ActionGuard<'a>), ToolError> {
        self.check_window()?;
        let tab = self.target_tab()?;
        let guard = self.begin(Some(&tab));
        self.prepare_tab(&tab).await?;
        self.ready(&tab).await?;
        self.refuse_while_dialog_open(&tab)?;
        let current = self.host.load_state(&tab).unwrap_or(NO_LOAD);
        self.host.shared().swap_mark(self.session, &tab, current);
        Ok((tab, guard))
    }

    fn refuse_while_dialog_open(&self, tab: &str) -> Result<(), ToolError> {
        let Some(info) = self.host.shared().dialogs.info(tab) else {
            return Ok(());
        };
        let brief = info.brief();
        Err(ToolError::dialog_open(format!(
            "a {} dialog is open on this tab: {}",
            info.kind.as_str(),
            brief["message"].as_str().unwrap_or_default()
        ))
        .with_hint(
            "call browser_dialog with status, accept or dismiss; browser_navigate, browser_history and closing the tab dismiss it",
        ))
    }

    fn dialog_output(&self, tab: &str) -> Value {
        let mut out = json!({"ok": true, "untrusted": true});
        if let Some(info) = self.host.shared().dialogs.info(tab) {
            out["dialog"] = info.brief();
        }
        out
    }

    fn attach_dialog(&self, tab: &str, out: &mut Value) {
        if let Some(info) = self.host.shared().dialogs.info(tab) {
            out["dialog"] = info.brief();
            out["untrusted"] = Value::Bool(true);
        }
    }

    /// Navigate, history and closing a tab cannot proceed while the page waits for an answer.
    fn dismiss_held_dialog(&self, tab: &str) -> Option<Value> {
        let info = self.host.shared().dialogs.info(tab)?;
        if !dismiss_if_held(self.host, tab, info.id) {
            return None;
        }
        self.host.emit_state(self.session);
        Some(json!({"type": info.kind.as_str(), "message": info.brief()["message"]}))
    }

    async fn with_popup(&mut self, tab: &str, mut out: Value) -> Result<Value, ToolError> {
        let host = self.host;
        let opened = self
            .guard(host.shared().wait_opened_tab(self.session, tab, POPUP_WAIT))
            .await?;
        if let Some(opened) = opened {
            out["untrusted"] = Value::Bool(true);
            out["opened_tab"] = json!({"tab_id": opened.tab_id, "url": page_url(&opened.url)});
        }
        Ok(out)
    }

    async fn runtime_tool(&mut self, name: &str, args: &Value) -> Result<Value, ToolError> {
        let (tab, _guard) = self.enter_page().await?;
        let call = runtime_call_for(name, args);
        let value = match self.engine(&tab, call, ACTION_TIMEOUT, true).await? {
            Engine::Value(value) => value,
            Engine::Dialog => return Ok(self.dialog_output(&tab)),
        };
        let mut out = if name == "browser_snapshot" {
            let mut snapshot = shape_snapshot(&engine_text(value)?)?;
            self.describe_page(&tab, &mut snapshot);
            snapshot
        } else {
            action_result(runtime_value(value)?)
        };
        self.attach_dialog(&tab, &mut out);
        self.with_popup(&tab, out).await
    }

    fn describe_page(&self, tab: &str, result: &mut Value) {
        let mirror_url = self
            .host
            .view(self.session)
            .tabs
            .iter()
            .find(|entry| entry.tab_id == tab)
            .map(|entry| entry.url.clone());
        let (url, title) = match self.host.page_info(tab) {
            Some(info) => (info.url, info.title),
            None => (mirror_url.unwrap_or_default(), String::new()),
        };
        result["tab_id"] = Value::String(tab.to_string());
        result["origin"] = Value::String(origin_of(&url));
        result["url"] = Value::String(page_url(&url));
        result["title"] = Value::String(page_title(&title));
        fit_result(result);
    }

    async fn evaluate(&mut self, args: &Value) -> Result<Value, ToolError> {
        let (tab, _guard) = self.enter_page().await?;
        let limit = Duration::from_millis(
            args.get("timeout_ms")
                .and_then(Value::as_u64)
                .unwrap_or(DEFAULT_EVALUATE_MS),
        );
        let code = string_arg(args, "code").unwrap_or_default().to_string();
        let value = match self
            .engine(&tab, Call::Evaluate(code), limit, false)
            .await?
        {
            Engine::Value(value) => value,
            Engine::Dialog => return Ok(self.dialog_output(&tab)),
        };
        let mut out = match &value {
            EngineValue::Json(text) => shape_evaluate(Some(text)),
            EngineValue::Undefined => shape_evaluate(None),
        };
        self.attach_dialog(&tab, &mut out);
        self.with_popup(&tab, out).await
    }

    async fn console(&mut self, args: &Value) -> Result<Value, ToolError> {
        let (tab, _guard) = self.enter_page().await?;
        let call = console_call(args);
        let value = match self.engine(&tab, call, ACTION_TIMEOUT, true).await? {
            Engine::Value(value) => value,
            Engine::Dialog => return Ok(self.dialog_output(&tab)),
        };
        shape_console(&engine_text(value)?)
    }

    async fn wait(&mut self, args: &Value) -> Result<Value, ToolError> {
        let ms = args
            .get("ms")
            .and_then(Value::as_u64)
            .unwrap_or(DEFAULT_WAIT_MS);
        let query = json!({
            "text": args.get("text").cloned().unwrap_or(Value::Null),
            "text_gone": args.get("text_gone").cloned().unwrap_or(Value::Null),
            "selector": args.get("selector").cloned().unwrap_or(Value::Null),
        });
        let wants_find = ["text", "text_gone", "selector"]
            .iter()
            .any(|key| args.get(key).is_some());
        let wants_load = bool_arg(args, "load", false);
        if !wants_find && !wants_load {
            let _guard = self.begin(None);
            self.guard(sleep(Duration::from_millis(ms))).await?;
            return Ok(json!({"ok": true, "waited_ms": ms}));
        }

        self.check_window()?;
        let tab = self.target_tab()?;
        let guard = self.begin(Some(&tab));
        self.prepare_tab(&tab).await?;
        self.ready(&tab).await?;
        self.refuse_while_dialog_open(&tab)?;
        let current = self.host.load_state(&tab).unwrap_or(NO_LOAD);
        let previous = self
            .host
            .shared()
            .swap_mark(self.session, &tab, current)
            .unwrap_or(current);
        let started = Instant::now();
        let limit = Duration::from_millis(ms);
        loop {
            if self.host.shared().dialogs.info(&tab).is_some() {
                return Ok(self.dialog_output(&tab));
            }
            let mut met = true;
            let waited_so_far = started.elapsed();
            if wants_load {
                let seq = self.host.load_state(&tab).map_or(0, |s| s.load_seq);
                met &= seq > previous.load_seq;
            }
            if wants_find && met {
                let call = runtime_call("find", vec![("query", query.clone())]);
                let value = match self
                    .engine(
                        &tab,
                        call,
                        limit.saturating_sub(waited_so_far) + ENGINE_SLACK,
                        true,
                    )
                    .await?
                {
                    Engine::Value(value) => value,
                    Engine::Dialog => return Ok(self.dialog_output(&tab)),
                };
                met &= runtime_value(value)?["met"] == true;
            }
            let waited = started.elapsed();
            if met {
                let out = json!({"ok": true, "waited_ms": waited.as_millis() as u64});
                drop(guard);
                return Ok(out);
            }
            if waited >= limit {
                return Err(ToolError::wait_timeout(format!(
                    "the condition did not hold within {ms} ms"
                )));
            }
            let host = self.host;
            let nap = WAIT_POLL.min(limit - waited);
            let dialog_raised = self
                .guard(async {
                    tokio::select! {
                        () = host.shared().dialogs.appeared(&tab) => true,
                        () = sleep(nap) => false,
                    }
                })
                .await?;
            if dialog_raised {
                return Ok(self.dialog_output(&tab));
            }
        }
    }

    /// `url_seq` rises when a load merely starts, so on its own it proves nothing for a
    /// cross-document navigation. It counts only as a same-document navigation (fragment,
    /// `pushState`): no load in flight and no commit for a settle period after the URL moved.
    async fn await_load(
        &mut self,
        tab: &str,
        mark: LoadState,
        same_document: bool,
    ) -> Result<bool, ToolError> {
        let host = self.host;
        let crash_before = host.crash_seq(tab);
        let started = Instant::now();
        let mut committed_at: Option<Instant> = None;
        let mut url_only_since: Option<Instant> = None;
        loop {
            // WebKit drops `is-loading` when the web process dies, which raises `load_seq`;
            // checking the crash first keeps a crash mid-load from reading as a finished load.
            if host.crash_seq(tab) > crash_before {
                return Err(ToolError::page_unresponsive("the page crashed"));
            }
            if host.shared().dialogs.info(tab).is_some() {
                return Ok(false);
            }
            if let Some(state) = host.load_state(tab) {
                if state.load_seq > mark.load_seq {
                    return Ok(true);
                }
                if state.commit_seq > mark.commit_seq {
                    committed_at.get_or_insert_with(Instant::now);
                    url_only_since = None;
                } else if same_document && state.url_seq > mark.url_seq && !state.loading {
                    let since = *url_only_since.get_or_insert_with(Instant::now);
                    if since.elapsed() >= SAME_DOCUMENT_SETTLE {
                        return Ok(true);
                    }
                } else {
                    url_only_since = None;
                }
            }
            if let Some(at) = committed_at
                && at.elapsed() >= NAVIGATE_TIMEOUT
            {
                return Ok(false);
            }
            if committed_at.is_none() && started.elapsed() >= NAVIGATE_TIMEOUT {
                return Err(self.unresponsive(tab, crash_before, NAVIGATE_TIMEOUT));
            }
            self.guard(sleep(POLL)).await?;
        }
    }

    fn loaded_page(&self, tab: &str, loaded: bool) -> Value {
        let (url, title) = match self.host.page_info(tab) {
            Some(info) => (info.url, info.title),
            None => (String::new(), String::new()),
        };
        let mut out = json!({
            "ok": true,
            "untrusted": true,
            "tab_id": tab,
            "url": page_url(&url),
            "title": page_title(&title),
            "loaded": loaded,
        });
        self.attach_dialog(tab, &mut out);
        out
    }

    fn loaded_with(&self, tab: &str, loaded: bool, dismissed: Option<Value>) -> Value {
        let mut out = self.loaded_page(tab, loaded);
        if let Some(dismissed) = dismissed {
            out["dismissed_dialog"] = dismissed;
        }
        out
    }

    async fn open_in_new_tab(&mut self, url: &str) -> Result<Value, ToolError> {
        let host = self.host;
        if host.shared().agent_tab_count(self.session) >= MAX_AGENT_TABS {
            return Err(ToolError::browser_unavailable(format!(
                "the agent already opened {MAX_AGENT_TABS} tabs in this session"
            ))
            .with_hint("close a tab you no longer need with browser_tabs close, then call again"));
        }
        let guard = self.begin(None);
        if !host.is_on(self.session) || *self.rx.borrow() != self.generation {
            return Err(ToolError::stopped("the user stopped the agent")
                .with_hint("the browser permission is off; the user turns it on again"));
        }
        let open = host.tab_open(self.session, url);
        tokio::pin!(open);
        let opened = match self.guard(&mut open).await {
            Ok(opened) => opened,
            Err(error) => {
                self.close_orphan(open).await;
                return Err(error);
            }
        };
        let tab = opened.map_err(nav_error)?;
        guard.retarget(&tab);
        let previous = host.shared().agent_tabs(self.session).target;
        host.shared().set_target(self.session, &tab, true);
        if let Err(error) = self.prepare_tab(&tab).await {
            self.discard_new_tab(&tab, previous).await;
            return Err(error);
        }
        let loaded = self.await_load(&tab, NO_LOAD, false).await?;
        Ok(self.loaded_page(&tab, loaded))
    }

    /// The frontend opens the tab whatever happens to the call, so a Stop or a cancel that cut
    /// `tab_open` still has to learn the id and close it.
    async fn close_orphan(&self, open: impl Future<Output = Result<String, HostError>>) {
        let Ok(Ok(tab)) = timeout(ORPHAN_WAIT, open).await else {
            return;
        };
        let host = self.host;
        if let Err(error) = host.tab_close(self.session, &tab).await {
            tracing::warn!("closing the tab {tab} opened during a stopped call failed: {error:?}");
        }
        host.shared().forget_tab(self.session, &tab);
    }

    async fn discard_new_tab(&self, tab: &str, previous: Option<String>) {
        let host = self.host;
        let shared = host.shared();
        if let Err(error) = host.tab_close(self.session, tab).await {
            tracing::warn!("closing the tab {tab} left by a failed agent open failed: {error:?}");
        }
        shared.forget_tab(self.session, tab);
        if let Some(previous) = previous {
            shared.set_target(self.session, &previous, false);
        }
    }

    async fn navigate(&mut self, args: &Value) -> Result<Value, ToolError> {
        let url = parse_navigation_url(string_arg(args, "url").unwrap_or_default())?;
        self.open_or_navigate(url, bool_arg(args, "new_tab", false))
            .await
    }

    async fn open_or_navigate(&mut self, url: url::Url, new_tab: bool) -> Result<Value, ToolError> {
        if self.host.app_origin_blocked(&url) {
            return Err(ToolError::origin_blocked(
                "the Nergal app origin is not reachable from the browser tools",
            ));
        }
        self.check_window()?;
        let existing = if new_tab {
            None
        } else {
            match self.target_tab() {
                Ok(tab) => Some(tab),
                Err(error) if error.reason == "no_browser_tab" => None,
                Err(error) => return Err(error),
            }
        };
        let Some(tab) = existing else {
            return self.open_in_new_tab(url.as_str()).await;
        };
        let host = self.host;
        let _guard = self.begin(Some(&tab));
        self.prepare_tab(&tab).await?;
        let dismissed = self.dismiss_held_dialog(&tab);
        let mark = host.load_state(&tab).unwrap_or(NO_LOAD);
        host.shared().swap_mark(self.session, &tab, mark);
        self.guard(host.navigate(&tab, url.as_str()))
            .await?
            .map_err(nav_error)?;
        let loaded = self.await_load(&tab, mark, true).await?;
        Ok(self.loaded_with(&tab, loaded, dismissed))
    }

    async fn history(&mut self, args: &Value) -> Result<Value, ToolError> {
        let action = match string_arg(args, "action") {
            Some("back") => HistoryAction::Back,
            Some("forward") => HistoryAction::Forward,
            _ => HistoryAction::Reload,
        };
        self.check_window()?;
        let tab = self.target_tab()?;
        let host = self.host;
        let _guard = self.begin(Some(&tab));
        self.prepare_tab(&tab).await?;
        let dismissed = self.dismiss_held_dialog(&tab);
        let mark = host.load_state(&tab).unwrap_or(NO_LOAD);
        host.shared().swap_mark(self.session, &tab, mark);
        self.guard(host.history(&tab, action))
            .await?
            .map_err(nav_error)?;
        let loaded = self.await_load(&tab, mark, true).await?;
        Ok(self.loaded_with(&tab, loaded, dismissed))
    }

    async fn tabs(&mut self, args: &Value) -> Result<Value, ToolError> {
        let host = self.host;
        let shared = host.shared();
        let mirror = host.view(self.session);
        match string_arg(args, "action") {
            Some("list") => Ok(tabs_list(&mirror, &shared.agent_tabs(self.session))),
            Some("open") => {
                let url = parse_navigation_url(string_arg(args, "url").unwrap_or_default())?;
                self.open_or_navigate(url, true).await
            }
            Some("switch") => {
                let id = string_arg(args, "tab_id").unwrap_or_default();
                let mut tabs = shared.agent_tabs(self.session);
                switch_target(&mirror, &mut tabs, id)?;
                shared.set_target(self.session, id, false);
                Ok(json!({"ok": true, "tab_id": id}))
            }
            _ => {
                let id = string_arg(args, "tab_id").unwrap_or_default();
                if !mirror.tabs.iter().any(|tab| tab.tab_id == id) {
                    return Err(ToolError::tab_not_found(format!(
                        "this session has no tab `{id}`"
                    ))
                    .with_hint("call browser_tabs with action list to see the tab ids"));
                }
                let _guard = self.begin(None);
                let dismissed = self.dismiss_held_dialog(id);
                self.guard(host.tab_close(self.session, id))
                    .await?
                    .map_err(nav_error)?;
                shared.forget_tab(self.session, id);
                host.release_lease(self.session, id);
                let mut out = json!({"ok": true, "tab_id": id});
                if let Some(dismissed) = dismissed {
                    out["dismissed_dialog"] = dismissed;
                }
                Ok(out)
            }
        }
    }
}

struct StagedUpload {
    copies: Vec<PathBuf>,
    sizes: Vec<(PathBuf, u64)>,
    inline: Option<Vec<Vec<u8>>>,
}

/// Reads every validated path once and works from those bytes only: the chooser gets a private
/// copy of them and the `DataTransfer` fallback sends them, so a file swapped after the
/// validation reaches neither. Bytes are kept only while the fallback could still carry them.
fn read_and_stage(
    files: &dyn FileProbe,
    store: &dyn UploadStore,
    session: &str,
    epoch: SessionEpoch,
    paths: &[PathBuf],
) -> Result<StagedUpload, ToolError> {
    let mut contents = Vec::with_capacity(paths.len());
    let mut sizes = Vec::with_capacity(paths.len());
    for path in paths {
        let unreadable =
            || ToolError::invalid_args(format!("`{}` can no longer be read", path.display()));
        let declared = files.metadata(path).map_err(|_| unreadable())?.len;
        let bytes = files.read_bounded(path, MAX_FILE_BYTES).map_err(|error| {
            if is_pseudo_fs_error(&error) {
                ToolError::path_not_allowed(format!(
                    "`{}` is not a regular file on disk",
                    path.display()
                ))
            } else {
                unreadable()
            }
        })?;
        sizes.push((path.clone(), declared.max(bytes.len() as u64)));
        contents.push(bytes);
    }
    let inputs: Vec<StagedInput<'_>> = paths
        .iter()
        .zip(&contents)
        .map(|(original, bytes)| StagedInput { original, bytes })
        .collect();
    let copies = store.stage_at(session, epoch, &inputs).map_err(|error| {
        if error.kind() == io::ErrorKind::QuotaExceeded {
            ToolError::invalid_args(format!(
                "this session already holds the {} GiB limit of private upload copies; they are freed when the session closes",
                SESSION_COPY_BUDGET / (1024 * 1024 * 1024)
            ))
        } else {
            ToolError::browser_unavailable("the files could not be prepared for the page")
        }
    })?;
    let total: u64 = sizes.iter().map(|(_, len)| len).sum();
    Ok(StagedUpload {
        copies,
        sizes,
        inline: (total <= FALLBACK_MAX_BYTES).then_some(contents),
    })
}

struct ArmGuard<'a> {
    shared: &'a BrowserAgentShared,
    tab: String,
}

impl Drop for ArmGuard<'_> {
    fn drop(&mut self) {
        self.shared.arms.clear(&self.tab);
    }
}

fn string_list(args: &Value, key: &str) -> Vec<String> {
    args.get(key)
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

impl<'a> Run<'a> {
    async fn dialog(&mut self, args: &Value) -> Result<Value, ToolError> {
        let tab = self.target_tab()?;
        let host = self.host;
        let dialogs = &host.shared().dialogs;
        let action = string_arg(args, "action").unwrap_or("status");
        if action == "status" {
            return Ok(json!({"ok": true, "untrusted": true, "dialog": dialogs.status(&tab)}));
        }
        let info = dialogs.take(&tab)?;
        let _guard = self.begin(Some(&tab));
        let answer = if action == "accept" {
            let text = (info.kind == DialogKind::Prompt).then(|| {
                string_arg(args, "text")
                    .map(str::to_string)
                    .or_else(|| info.default_text.clone())
                    .unwrap_or_default()
            });
            DialogAnswer::Accept { text }
        } else {
            DialogAnswer::Dismiss
        };
        host.dialog_answer(&tab, info.id, answer)
            .map_err(|error| ToolError::browser_unavailable(describe(&error)))?;
        host.emit_state(self.session);
        Ok(json!({"ok": true}))
    }

    async fn await_chooser(&mut self, tab: &str) -> Result<bool, ToolError> {
        let host = self.host;
        let deadline = Instant::now() + CHOOSER_WAIT;
        loop {
            if !host.shared().arms.is_armed(tab, host.access().now()) {
                return Ok(true);
            }
            if Instant::now() >= deadline {
                return Ok(false);
            }
            self.guard(sleep(POLL)).await?;
        }
    }

    async fn upload(&mut self, args: &Value) -> Result<ToolOutput, ToolError> {
        let host = self.host;
        let files = host.file_probe();
        let canonical = validate_paths(
            &string_list(args, "paths"),
            &host.protected_roots(),
            &*files,
        )?;
        let element = string_arg(args, "ref").unwrap_or_default().to_string();
        let (tab, _guard) = self.enter_page().await?;
        let staged = {
            let (files, store) = (files.clone(), host.upload_store());
            let (session, paths) = (self.session.to_string(), canonical.clone());
            let epoch = store.epoch(&session);
            self.guard(tokio::task::spawn_blocking(move || {
                read_and_stage(&*files, &*store, &session, epoch, &paths)
            }))
            .await?
            .map_err(|error| ToolError::browser_unavailable(error.to_string()))??
        };
        host.shared()
            .arms
            .arm(&tab, staged.copies.clone(), host.access().now());
        let _arm = ArmGuard {
            shared: host.shared(),
            tab: tab.clone(),
        };
        let click = runtime_call(
            "click",
            vec![
                ("ref", json!(element)),
                ("opts", json!({"button": "left", "double": false})),
            ],
        );
        match self.engine(&tab, click, ACTION_TIMEOUT, true).await? {
            Engine::Dialog => return Ok(ToolOutput::of(self.dialog_output(&tab))),
            Engine::Value(value) => {
                runtime_value(value)?;
            }
        }
        let names: Vec<String> = canonical
            .iter()
            .filter_map(|path| path.file_name())
            .map(|name| name.to_string_lossy().into_owned())
            .collect();
        if self.await_chooser(&tab).await? {
            let attached = host
                .shared()
                .arms
                .take_answered(&tab)
                .unwrap_or(staged.copies.len());
            return Ok(ToolOutput::of(
                json!({"ok": true, "attached": attached, "names": &names[..attached.min(names.len())]}),
            ));
        }
        host.shared().arms.clear(&tab);
        let plan = fallback_plan(&staged.sizes)?;
        let inline = staged
            .inline
            .ok_or_else(|| ToolError::invalid_args("the files can no longer be read"))?;
        let payload: Vec<Value> = plan
            .iter()
            .zip(&inline)
            .map(|(file, bytes)| {
                json!({
                    "name": file.name,
                    "mime": file.mime,
                    "b64": STANDARD.encode(bytes),
                })
            })
            .collect();
        if host.shared().dialogs.info(&tab).is_some() {
            return Ok(ToolOutput::of(self.dialog_output(&tab)));
        }
        let attach = runtime_call(
            "attachFiles",
            vec![("ref", json!(element)), ("files", Value::Array(payload))],
        );
        let value = match self.engine(&tab, attach, ACTION_TIMEOUT, true).await? {
            Engine::Value(value) => value,
            Engine::Dialog => return Ok(ToolOutput::of(self.dialog_output(&tab))),
        };
        let attached = runtime_value(value)?["attached"]
            .as_u64()
            .unwrap_or(plan.len() as u64);
        let kept = usize::try_from(attached).map_or(names.len(), |n| n.min(names.len()));
        Ok(ToolOutput::of(
            json!({"ok": true, "attached": attached, "names": &names[..kept]}),
        ))
    }

    async fn screenshot(&mut self, args: &Value) -> Result<ToolOutput, ToolError> {
        let host = self.host;
        let (tab, _guard) = self.enter_page().await?;
        let element = string_arg(args, "ref");
        let measure = runtime_call(
            "rect",
            vec![("ref", element.map_or(Value::Null, |element| json!(element)))],
        );
        let value = match self.engine(&tab, measure, ACTION_TIMEOUT, true).await? {
            Engine::Value(value) => value,
            Engine::Dialog => return Ok(ToolOutput::of(self.dialog_output(&tab))),
        };
        let rect = runtime_value(value)?;
        let number = |key: &str| rect[key].as_f64().unwrap_or(0.0);
        let dpr = Some(number("devicePixelRatio"))
            .filter(|ratio| *ratio > 0.0)
            .unwrap_or(1.0);
        let css = CssRect {
            x: number("x"),
            y: number("y"),
            width: number("width"),
            height: number("height"),
        };
        let device = |css: f64| (css * dpr).round().max(0.0) as u32;
        let plan = plan_output_sized(
            device(css.width),
            device(css.height),
            dpr,
            number("scrollWidth"),
            number("scrollHeight"),
            bool_arg(args, "full_page", false) && element.is_none(),
            element.map(|_| css),
        );
        let crash_before = host.crash_seq(&tab);
        let raw = self
            .guard(timeout(SNAPSHOT_TIMEOUT, host.snapshot(&tab, plan.region)))
            .await?
            .map_err(|_| self.unresponsive(&tab, crash_before, SNAPSHOT_TIMEOUT))?
            .map_err(|error| ToolError::snapshot_failed(describe(&error)))?;
        let rendered = self
            .guard(tokio::task::spawn_blocking(move || render(&raw, &plan)))
            .await?
            .map_err(|error| ToolError::snapshot_failed(error.to_string()))?
            .map_err(ToolError::snapshot_failed)?;
        let mut out = json!({
            "ok": true,
            "untrusted": true,
            "width": rendered.width,
            "height": rendered.height,
            "truncated": plan.truncated,
        });
        if plan.truncated {
            let cut = cut_dimension(
                device(number("scrollWidth").max(0.0)).max(device(css.width)),
                device(number("scrollHeight").max(0.0)),
            );
            out["hint"] = Value::String(format!(
                "the page is {cut} than the capture limit; scroll and capture again for the rest"
            ));
        }
        Ok(ToolOutput {
            json: out,
            image: Some(ImagePart {
                mime: rendered.mime.to_string(),
                data_b64: STANDARD.encode(&rendered.bytes),
            }),
        })
    }
}

fn describe(error: &HostError) -> String {
    match error {
        HostError::Engine(message) | HostError::Unavailable(message) => message.clone(),
        HostError::NoRuntime => "the page has no runtime yet".into(),
        HostError::DocumentGone => "the page navigated during the call".into(),
    }
}

fn is_plain_sleep(name: &str, args: &Value) -> bool {
    name == "browser_wait"
        && !bool_arg(args, "load", false)
        && ["text", "text_gone", "selector"]
            .iter()
            .all(|key| args.get(key).is_none())
}

fn origin_of(url: &str) -> String {
    url::Url::parse(url)
        .map(|parsed| crate::browser::loggable_url(&parsed))
        .unwrap_or_default()
}

fn action_result(parsed: Value) -> Value {
    let mut out = json!({"ok": true});
    if let Some(fired) = parsed["fired"].as_array() {
        let names: Vec<Value> = fired
            .iter()
            .filter_map(Value::as_str)
            .take(32)
            .map(|name| Value::String(name.chars().take(40).collect()))
            .collect();
        out["fired"] = Value::Array(names);
    }
    out
}

fn runtime_call_for(name: &str, args: &Value) -> EngineCall {
    let get = |key: &str| args.get(key).cloned().unwrap_or(Value::Null);
    match name {
        "browser_snapshot" => runtime_call(
            "snapshot",
            vec![("opts", json!({"text": bool_arg(args, "text", true)}))],
        ),
        "browser_click" => runtime_call(
            "click",
            vec![
                ("ref", get("ref")),
                (
                    "opts",
                    json!({
                        "button": string_arg(args, "button").unwrap_or("left"),
                        "double": bool_arg(args, "double", false),
                    }),
                ),
            ],
        ),
        "browser_hover" => runtime_call("hover", vec![("ref", get("ref"))]),
        "browser_type" => runtime_call(
            "type",
            vec![
                ("ref", get("ref")),
                ("text", get("text")),
                (
                    "opts",
                    json!({
                        "append": bool_arg(args, "append", false),
                        "submit": bool_arg(args, "submit", false),
                    }),
                ),
            ],
        ),
        "browser_fill" => runtime_call(
            "fill",
            vec![
                ("fields", get("fields")),
                ("submit", json!(bool_arg(args, "submit", false))),
            ],
        ),
        "browser_select" => {
            let values = match args.get("values") {
                Some(values) => values.clone(),
                None => json!([get("value")]),
            };
            runtime_call("select", vec![("ref", get("ref")), ("values", values)])
        }
        "browser_press_key" => {
            runtime_call("press", vec![("key", get("key")), ("ref", get("ref"))])
        }
        "browser_scroll" => runtime_call(
            "scroll",
            vec![("ref", get("ref")), ("direction", get("direction"))],
        ),
        _ => runtime_call(
            "drag",
            vec![("from", get("from_ref")), ("to", get("to_ref"))],
        ),
    }
}
