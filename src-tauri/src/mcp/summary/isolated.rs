//! One prompt over untrusted content, sent to the summary backend without tools and only with
//! the consent of AI summaries.
//!
//! The webview is not a trust boundary, so that consent is checked here on every run.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::Duration;

use anyhow::Result;
use async_trait::async_trait;
use dashmap::DashMap;
use tauri::{AppHandle, Manager};
use tokio::sync::{Notify, Semaphore};

use crate::agents::HeadlessPrintCommand;
use crate::agents::state::AgentRuntimeState;
use crate::config::{Config, SummaryBackend, SummaryConfig};

/// The prompt is one argv item, which Linux limits to 131,072 bytes.
pub const INPUT_MAX_BYTES: usize = 100_000;
const WAIT_LIMIT: Duration = Duration::from_secs(120);
const ERROR_MAX_CHARS: usize = 200;

#[async_trait]
pub trait IsolatedEnv: Send + Sync {
    /// Runs before every check, so the reads below answer with the state of that moment.
    async fn refresh(&self) {}
    fn config(&self) -> Config;
    /// Headless command of the default agent, before the `agent_command` override.
    fn default_agent_command(&self, cfg: &Config) -> Option<HeadlessPrintCommand>;
    fn api_key(&self) -> Result<Option<String>>;
    fn slots(&self) -> &Semaphore;
    async fn call(
        &self,
        cfg: &SummaryConfig,
        agent_cmd: Option<HeadlessPrintCommand>,
        instruction: &str,
        label: &str,
        content: &str,
    ) -> Result<String>;
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct IsolatedError {
    pub code: &'static str,
    pub message: String,
}

pub fn error(code: &'static str) -> IsolatedError {
    IsolatedError {
        code,
        message: String::new(),
    }
}

pub fn failed(message: &str) -> IsolatedError {
    IsolatedError {
        code: "failed",
        message: message.chars().take(ERROR_MAX_CHARS).collect(),
    }
}

#[derive(Default)]
struct Cancel {
    cancelled: AtomicBool,
    notify: Notify,
}

fn running() -> &'static DashMap<String, Arc<Cancel>> {
    static M: OnceLock<DashMap<String, Arc<Cancel>>> = OnceLock::new();
    M.get_or_init(DashMap::new)
}

/// Makes a run cancellable for as long as it lives.
pub struct Guard {
    id: String,
    cancel: Arc<Cancel>,
}

impl Guard {
    pub fn is_cancelled(&self) -> bool {
        self.cancel.cancelled.load(Ordering::SeqCst)
    }

    async fn cancelled(&self) {
        if !self.is_cancelled() {
            self.cancel.notify.notified().await;
        }
    }
}

impl Drop for Guard {
    fn drop(&mut self) {
        running().remove_if(&self.id, |_, cancel| Arc::ptr_eq(cancel, &self.cancel));
    }
}

pub fn begin(request_id: &str) -> Guard {
    let cancel = Arc::new(Cancel::default());
    running().insert(request_id.to_string(), cancel.clone());
    Guard {
        id: request_id.to_string(),
        cancel,
    }
}

pub fn cancel(request_id: &str) {
    if let Some(cancel) = running().get(request_id) {
        cancel.cancelled.store(true, Ordering::SeqCst);
        // Stores a permit, so a cancel that arrives before the wait is not lost.
        cancel.notify.notify_one();
    }
}

/// The project whose opt-out applies, asked again at every check.
pub type Project<'a> = &'a (dyn Fn() -> Result<PathBuf, IsolatedError> + Sync);

/// The same rule as the flags of `spawn_plan`: only this file name is started with no tools.
fn is_tool_free(command: &HeadlessPrintCommand) -> bool {
    std::path::Path::new(&command.binary)
        .file_name()
        .and_then(|name| name.to_str())
        == Some("claude")
}

/// What one passed check allows: the settings to call with and the default agent's command.
struct Grant {
    cfg: Config,
    agent_cmd: Option<HeadlessPrintCommand>,
}

/// Every consent check, against the state of this moment.
async fn authorize(
    env: &dyn IsolatedEnv,
    guard: &Guard,
    project: Project<'_>,
) -> Result<Grant, IsolatedError> {
    tokio::select! {
        biased;
        () = guard.cancelled() => return Err(error("cancelled")),
        () = env.refresh() => {}
    }
    let cfg = env.config();
    let project = project()?;
    if cfg.summary.backend == SummaryBackend::Off {
        return Err(error("off"));
    }
    let mut agent_cmd = None;
    match cfg.effective_summary_backend(&project) {
        SummaryBackend::Off => return Err(error("project_off")),
        SummaryBackend::AgentCli => {
            let default = env.default_agent_command(&cfg);
            let command = super::resolve_agent_command(&cfg.summary, default.clone());
            if !command.as_ref().is_some_and(is_tool_free) {
                return Err(error("needs_tool_free"));
            }
            agent_cmd = default;
        }
        SummaryBackend::ApiKey => {
            let set =
                |field: &Option<String>| field.as_deref().is_some_and(|v| !v.trim().is_empty());
            if !set(&cfg.summary.api_base_url) || !set(&cfg.summary.api_model) {
                return Err(error("not_configured"));
            }
            let key = env.api_key().map_err(|e| failed(&format!("{e:#}")))?;
            if key.is_none_or(|key| key.is_empty()) {
                return Err(error("not_configured"));
            }
        }
    }
    Ok(Grant { cfg, agent_cmd })
}

/// The refusal, if there is one, without a process or a network call.
pub async fn check(
    env: &dyn IsolatedEnv,
    guard: &Guard,
    project: Project<'_>,
) -> Result<(), IsolatedError> {
    authorize(env, guard, project).await.map(|_| ())
}

pub async fn run_isolated_prompt(
    env: &dyn IsolatedEnv,
    guard: &Guard,
    project: Project<'_>,
    instruction: &str,
    label: &str,
    content: &str,
) -> Result<String, IsolatedError> {
    if content.len() > INPUT_MAX_BYTES {
        return Err(error("too_large"));
    }
    if guard.is_cancelled() {
        return Err(error("cancelled"));
    }
    let _slot = tokio::select! {
        biased;
        () = guard.cancelled() => return Err(error("cancelled")),
        slot = tokio::time::timeout(WAIT_LIMIT, env.slots().acquire()) => match slot {
            Ok(Ok(slot)) => slot,
            _ => return Err(error("busy")),
        },
    };
    // The wait can be long, and the user may have withdrawn consent or moved the model since.
    let grant = authorize(env, guard, project).await?;
    // The timer goes before the call, so the inner limit of the CLI never decides the message.
    tokio::select! {
        biased;
        () = guard.cancelled() => Err(error("cancelled")),
        () = tokio::time::sleep(WAIT_LIMIT) => Err(error("timeout")),
        reply = env.call(&grant.cfg.summary, grant.agent_cmd, instruction, label, content) => {
            reply.map_err(|e| failed(&format!("{e:#}")))
        }
    }
}

/// The body of an answer, without the one code fence that models like to add.
pub fn unfence(reply: &str) -> Option<&str> {
    let mut body = reply.trim();
    if let Some(fenced) = body.strip_prefix("```") {
        body = fenced.split_once('\n')?.1.trim_end().strip_suffix("```")?;
    }
    Some(body.trim())
}

/// One read of disk and keyring. The default has summaries off, so a failed read refuses.
#[derive(Default)]
struct Settings {
    cfg: Config,
    key: Option<Result<Option<String>>>,
}

pub struct AppEnv {
    app: AppHandle,
    last: Mutex<Settings>,
}

impl AppEnv {
    pub fn new(app: AppHandle) -> Self {
        Self {
            app,
            last: Mutex::default(),
        }
    }

    fn last(&self) -> MutexGuard<'_, Settings> {
        self.last.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Reloads off the async threads, together with whatever else the caller reads from the app.
    pub async fn reload<T: Default + Send + 'static>(
        &self,
        also: impl FnOnce(&AppHandle) -> T + Send + 'static,
    ) -> T {
        let app = self.app.clone();
        let read = tokio::task::spawn_blocking(move || {
            let cfg = Config::load_read_only();
            let key = (cfg.summary.backend == SummaryBackend::ApiKey).then(super::load_api_key);
            (Settings { cfg, key }, also(&app))
        })
        .await;
        let (settings, also) = read.unwrap_or_default();
        *self.last() = settings;
        also
    }
}

#[async_trait]
impl IsolatedEnv for AppEnv {
    async fn refresh(&self) {
        self.reload(|_| ()).await;
    }

    fn config(&self) -> Config {
        self.last().cfg.clone()
    }

    fn default_agent_command(&self, cfg: &Config) -> Option<HeadlessPrintCommand> {
        self.app
            .try_state::<AgentRuntimeState>()
            .and_then(|agents| {
                agents.headless_print_command(cfg.default_agent.as_deref().unwrap_or("claude-code"))
            })
    }

    fn api_key(&self) -> Result<Option<String>> {
        self.last().key.take().unwrap_or(Ok(None))
    }

    fn slots(&self) -> &Semaphore {
        super::runner::gen_semaphore()
    }

    async fn call(
        &self,
        cfg: &SummaryConfig,
        agent_cmd: Option<HeadlessPrintCommand>,
        instruction: &str,
        label: &str,
        content: &str,
    ) -> Result<String> {
        let summary =
            super::summarize_text(cfg.backend, cfg, agent_cmd, instruction, label, content).await?;
        Ok(summary.text)
    }
}
