//! Codex adapter — implements [`AgentAdapter`] reusing the FileHooks
//! transport. Hook events flow through the same Unix socket dispatcher
//! as CC; the adapter primarily contributes detection, cost extraction,
//! and the hooks.json setup helper.

use std::collections::HashSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use async_trait::async_trait;
use dashmap::DashMap;

use std::path::{Path, PathBuf};

use super::rollout_resolver::{RolloutTarget, load_candidates, parse_session_meta};
use super::rollout_tail::{PollSchedule, RolloutTailHandle, start_rollout_tail};
use super::transcript::parse_transcript_line;
use crate::agents::{
    AdapterError, AgentAdapter, AgentCapabilities, AgentCapability, AgentId, ContextInjection,
    DetectionResult, EventSink, PlanCapability, ResumeTraits, SessionProbe, SpawnContext,
    SpawnSpec, ThemePalette, TranscriptEvent, Transport, fold_prompt_preamble, write_atomic,
};
use crate::hooks::events::HookEvent;
use crate::models::Session;

pub struct CodexAdapter {
    capabilities: AgentCapabilities,
    /// Root of the codex user config (`~/.codex` in practice). Captured at
    /// construction so theme writes go to a hermetic location in tests.
    config_root: PathBuf,
    /// Active rollout tails (one per live session) feeding status-bar
    /// telemetry and thread binding. Cleared on `stop_event_pump`.
    tails: Arc<DashMap<String, RunningTail>>,
    launches: Arc<DashMap<String, Launch>>,
    launch_counter: AtomicU64,
    /// Lets a tail skip a rollout another session's tail already bound.
    bound_threads: Arc<DashMap<String, String>>,
    /// Rollout file of the bound thread; the session directory's marker
    /// points at it so a closed session stays listed.
    bound_rollouts: Arc<DashMap<String, PathBuf>>,
    probe: parking_lot::Mutex<Option<Arc<dyn SessionProbe>>>,
    /// cwd captured at spawn, so the rollout tail can match the right
    /// `rollout-*.jsonl` by its `session_meta.cwd` (newest-after-spawn alone
    /// grabs the wrong file when another codex session is around or on resume).
    session_cwds: Arc<DashMap<String, PathBuf>>,
    /// Output of `codex --version`, cached by `refresh_version`; `spawn` is
    /// synchronous and cannot probe it.
    version: Arc<parking_lot::Mutex<Option<String>>>,
}

impl Default for CodexAdapter {
    fn default() -> Self {
        Self::new()
    }
}

impl CodexAdapter {
    pub fn new() -> Self {
        let home = dirs::home_dir().unwrap_or_default();
        Self::with_config_root(home.join(".codex"))
    }

    /// Constructor for tests that need a hermetic config root. Production
    /// code always goes through [`Self::new`].
    fn with_config_root(config_root: PathBuf) -> Self {
        Self {
            capabilities: AgentCapabilities {
                // Codex has permission prompts via PermissionRequest hooks
                // (same shape as CC). It has no plan-mode equivalent; its
                // update_plan tool feeds the task list. The rollout JSONL is structured but
                // not as rich as CC's transcript for annotations injection.
                flags: AgentCapability::ASK_USER_BLOCKING
                    | AgentCapability::TOOL_CALL_EVENTS
                    | AgentCapability::STRUCTURED_TRANSCRIPT
                    | AgentCapability::TASK_LIST
                    | AgentCapability::RAW_COST_PER_MESSAGE
                    | AgentCapability::SESSION_RESUME
                    | AgentCapability::SESSION_PICKER
                    | AgentCapability::THEME_SYNC,
                supported_models: vec![],
            },
            config_root,
            tails: Arc::new(DashMap::new()),
            launches: Arc::new(DashMap::new()),
            launch_counter: AtomicU64::new(0),
            bound_threads: Arc::new(DashMap::new()),
            bound_rollouts: Arc::new(DashMap::new()),
            probe: parking_lot::Mutex::new(None),
            session_cwds: Arc::new(DashMap::new()),
            version: Arc::new(parking_lot::Mutex::new(None)),
        }
    }
}

struct RunningTail {
    handle: RolloutTailHandle,
    generation: u64,
    target: RolloutTarget,
}

#[derive(Clone)]
enum LaunchKind {
    Fresh,
    Modified,
    ById(String),
}

#[derive(Clone)]
struct Launch {
    kind: LaunchKind,
    spawned_at: u64,
    generation: u64,
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn threads_bound_by_others(bound: &DashMap<String, String>, session: &str) -> HashSet<String> {
    bound
        .iter()
        .filter(|e| e.key() != session)
        .map(|e| e.value().clone())
        .collect()
}

fn is_current_launch(launches: &DashMap<String, Launch>, session: &str, generation: u64) -> bool {
    launches
        .get(session)
        .is_some_and(|l| l.generation == generation)
}

fn is_current_tail(
    tails: &DashMap<String, RunningTail>,
    launches: &DashMap<String, Launch>,
    session: &str,
    generation: u64,
) -> bool {
    is_current_launch(launches, session, generation)
        && tails
            .get(session)
            .is_some_and(|t| t.generation == generation)
}

fn bind_if_current(
    tails: &DashMap<String, RunningTail>,
    launches: &DashMap<String, Launch>,
    bound: &DashMap<String, String>,
    session: &str,
    generation: u64,
    thread_id: &str,
) {
    if is_current_tail(tails, launches, session, generation) {
        bound.insert(session.to_string(), thread_id.to_string());
    }
}

fn bind_rollout_if_current(
    tails: &DashMap<String, RunningTail>,
    launches: &DashMap<String, Launch>,
    rollouts: &DashMap<String, PathBuf>,
    session: &str,
    generation: u64,
    path: PathBuf,
) {
    if is_current_tail(tails, launches, session, generation) {
        rollouts.insert(session.to_string(), path);
    }
}

fn rollout_path_of(sessions_root: &Path, thread_id: &str) -> Option<PathBuf> {
    let target = RolloutTarget::ById {
        thread_id: thread_id.to_string(),
    };
    load_candidates(sessions_root, &target)
        .into_iter()
        .find(|(_, _, line)| parse_session_meta(line).is_some_and(|m| m.id == thread_id))
        .map(|(path, _, _)| path)
}

impl CodexAdapter {
    fn record_launch(&self, session: &str, resume_from: Option<&str>, now: u64) {
        let kind = match resume_from {
            None => LaunchKind::Fresh,
            Some("continue" | "resume_pick") => LaunchKind::Modified,
            Some(id) => LaunchKind::ById(id.to_string()),
        };
        let generation = self.launch_counter.fetch_add(1, Ordering::SeqCst) + 1;
        self.launches.insert(
            session.to_string(),
            Launch {
                kind,
                spawned_at: now,
                generation,
            },
        );
    }

    fn launch_generation(&self, session: &str) -> Option<u64> {
        self.launches.get(session).map(|l| l.generation)
    }

    fn launch_target(&self, session: &str) -> Option<RolloutTarget> {
        let launch = self.launches.get(session)?.clone();
        let cwd = || self.session_cwds.get(session).map(|c| c.clone());
        match launch.kind {
            LaunchKind::ById(thread_id) => Some(RolloutTarget::ById { thread_id }),
            LaunchKind::Fresh => Some(RolloutTarget::Fresh {
                cwd: cwd()?,
                spawned_at: launch.spawned_at,
            }),
            LaunchKind::Modified => Some(RolloutTarget::Modified {
                cwd: cwd()?,
                spawned_at: launch.spawned_at,
            }),
        }
    }

    #[cfg(test)]
    fn running_tail(&self, session: &str) -> Option<(u64, RolloutTarget)> {
        self.tails
            .get(session)
            .map(|t| (t.generation, t.target.clone()))
    }

    #[cfg(test)]
    fn bind_thread(&self, session: &str, generation: u64, thread_id: &str) {
        bind_if_current(
            &self.tails,
            &self.launches,
            &self.bound_threads,
            session,
            generation,
            thread_id,
        );
    }

    #[cfg(test)]
    fn taken_ids_for(&self, session: &str) -> HashSet<String> {
        threads_bound_by_others(&self.bound_threads, session)
    }
}

const NO_DAEMON_SINCE: (u64, u64, u64) = (0, 156, 0);

/// An unknown or unparseable version gets the flag: a current Codex is the
/// likelier install, and a missing flag lets Codex spawn its daemon.
fn supports_no_daemon(version: Option<&str>) -> bool {
    let parsed = version.and_then(|raw| {
        let token = raw
            .split_whitespace()
            .find(|t| t.starts_with(|c: char| c.is_ascii_digit()))?;
        let mut parts = token.split(['.', '-', '+']).map(|p| p.parse::<u64>().ok());
        Some((parts.next()??, parts.next()??, parts.next()??))
    });
    parsed.is_none_or(|v| v >= NO_DAEMON_SINCE)
}

/// Mode and permission args of `codex`, without the launch prompt (it travels out of band) and
/// without the leading config pair that `codex_launch_args` prepends. The
/// preset only applies to a fresh launch: `resume` reuses the stored session's.
pub(super) fn codex_args(
    resume_from: Option<&str>,
    preset: crate::models::PermissionPreset,
    version: Option<&str>,
) -> Vec<String> {
    let mut args: Vec<String> = Vec::new();
    if supports_no_daemon(version) {
        args.push("--no-daemon".into());
    }
    // Sentinels shared with the rest of the adapters:
    //   - "continue"    → `codex resume --last`     (latest session)
    //   - "resume_pick" → `codex resume`            (Codex shows a picker)
    //   - "<any other>" → `codex resume <id>`       (specific Codex session)
    match resume_from {
        None => {}
        Some("continue") => {
            args.push("resume".into());
            args.push("--last".into());
        }
        Some("resume_pick") => args.push("resume".into()),
        Some(id) => {
            args.push("resume".into());
            args.push(id.to_string());
        }
    }
    // Verified against codex-cli 0.139.0: `--full-auto` was REMOVED; the modern
    // equivalent is `--ask-for-approval never --sandbox workspace-write`. Bypass
    // drops the sandbox too. Plan/Auto stay unmapped (Codex plan mode is TUI-only).
    if resume_from.is_none() {
        match preset {
            crate::models::PermissionPreset::AcceptEdits => {
                args.push("--ask-for-approval".into());
                args.push("never".into());
                args.push("--sandbox".into());
                args.push("workspace-write".into());
            }
            crate::models::PermissionPreset::Bypass => {
                args.push("--dangerously-bypass-approvals-and-sandbox".into());
            }
            _ => {}
        }
    }
    args
}

#[async_trait]
impl AgentAdapter for CodexAdapter {
    fn id(&self) -> AgentId {
        AgentId::codex()
    }

    fn display_name(&self) -> &str {
        "Codex"
    }

    fn capabilities(&self) -> &AgentCapabilities {
        &self.capabilities
    }

    fn headless_print_command(&self) -> Option<crate::agents::HeadlessPrintCommand> {
        // `codex exec` runs non-interactively; stdout carries a banner, so the
        // final message is read from the `--output-last-message` file instead.
        Some(crate::agents::HeadlessPrintCommand {
            binary: "codex".into(),
            args: vec!["exec".into()],
            output: crate::agents::HeadlessOutput::LastMessageFile {
                flag: "--output-last-message".into(),
            },
        })
    }

    fn transport(&self) -> Transport {
        let settings_path = super::setup::codex_hooks_path().unwrap_or_default();
        Transport::FileHooks {
            settings_path,
            hook_event_names: vec![
                "SessionStart",
                "SessionEnd",
                "PreToolUse",
                "PostToolUse",
                "UserPromptSubmit",
                "Stop",
            ],
        }
    }

    fn requires_nergal_setup(&self) -> bool {
        true
    }

    async fn detect(&self) -> DetectionResult {
        let home = dirs::home_dir().unwrap_or_default();
        let config_dir = home.join(".codex");
        let binary_path = which::which("codex").ok();
        let trusted_for_project = read_trust_for_cwd().await;
        // The binary on PATH is the authoritative install signal. Lingering
        // `~/.codex` from a previous install would otherwise mark the agent
        // as available even after the binary has been removed.
        DetectionResult {
            installed: binary_path.is_some(),
            binary_path,
            config_path: if config_dir.exists() {
                Some(config_dir)
            } else {
                None
            },
            version: None,
            trusted_for_project,
        }
    }

    async fn refresh_version(&self) -> Option<String> {
        let mut cmd = tokio::process::Command::new("codex");
        crate::platform_spawn::NoWindow::no_window(&mut cmd);
        let out = cmd.arg("--version").output().await.ok()?;
        let raw = String::from_utf8_lossy(&out.stdout).trim().to_string();
        let version = if raw.is_empty() { None } else { Some(raw) };
        *self.version.lock() = version.clone();
        version
    }

    fn spawn(&self, ctx: &SpawnContext<'_>) -> Result<SpawnSpec, AdapterError> {
        self.session_cwds
            .insert(ctx.session_id.to_string(), ctx.cwd.to_path_buf());
        self.record_launch(ctx.session_id, ctx.resume_from, now_secs());
        let binary = which::which("codex")
            .map_err(|e| AdapterError::Transport(anyhow::anyhow!("codex not on PATH: {e}")))?;
        let preset = ctx
            .launch_options
            .map(|opts| opts.permission_preset)
            .unwrap_or_default();
        let version = self.version.lock().clone();
        let args = super::update_plan_flag::codex_launch_args(
            ctx.resume_from,
            preset,
            version.as_deref(),
            super::update_plan_flag::codex_config_text().as_deref(),
        );
        // Codex takes the prompt as a positional `[PROMPT]` arg, which the
        // `resume` subcommand reinterprets as a session id — so the preamble
        // only rides a fresh launch. Re-inject on resume falls to the next turn.
        // It stays out of `args` so the PTY layer can hand it over through a
        // file, after `--`, without the shell parsing it.
        let prompt = if ctx.resume_from.is_none() {
            fold_prompt_preamble(ctx.injected_context, ctx.initial_prompt).map(|text| {
                crate::agents::LaunchPrompt {
                    text,
                    attach: crate::agents::PromptAttach::AfterDoubleDash,
                }
            })
        } else {
            None
        };
        let env = self.launch_env(ctx.session_id);
        Ok(SpawnSpec {
            binary,
            args,
            env,
            prompt,
        })
    }

    fn permission_presets(&self) -> &'static [crate::models::PermissionPreset] {
        use crate::models::PermissionPreset as P;
        // No Plan/Auto: Codex plan mode is TUI-only, no CLI flag.
        &[P::Default, P::AcceptEdits, P::Bypass]
    }

    fn context_injection(&self) -> ContextInjection {
        ContextInjection::PromptPreamble
    }

    fn parse_transcript_line(&self, line: &str) -> Option<TranscriptEvent> {
        parse_transcript_line(line)
    }

    fn plan_capability(&self, _session: &Session, _cwd: &Path) -> PlanCapability {
        // SCOPE: Codex plan mode is TUI-only (no on-disk artifact). Re-evaluate
        // if a future change wires rollout-JSONL extraction.
        PlanCapability::NotApplicable
    }

    async fn start_event_pump(
        &self,
        session_id: &str,
        sink: EventSink,
    ) -> Result<(), AdapterError> {
        // A relaunch after a close reuses the session id, so the tail of the
        // earlier launch must give way to one with the new launch kind.
        if self.launch_generation(session_id).is_none() {
            self.record_launch(session_id, None, now_secs());
        }
        let Some(generation) = self.launch_generation(session_id) else {
            return Ok(());
        };
        if self
            .tails
            .get(session_id)
            .is_some_and(|t| t.generation == generation)
        {
            return Ok(());
        }
        let Some(target) = self.launch_target(session_id) else {
            tracing::warn!(
                session_id,
                "codex launch has no cwd; rollout tail not started"
            );
            return Ok(());
        };
        if let Some((_, old)) = self.tails.remove(session_id) {
            tracing::debug!(session_id, old = ?old.target, new = ?target, "replacing codex rollout tail");
            self.bound_threads.remove(session_id);
            self.bound_rollouts.remove(session_id);
            old.handle.cancel().await;
        }

        let (relay_tx, mut relay_rx) = tokio::sync::mpsc::unbounded_channel();
        let tails = self.tails.clone();
        let launches = self.launches.clone();
        let bound = self.bound_threads.clone();
        let rollouts = self.bound_rollouts.clone();
        let sessions_root = self.config_root.join("sessions");
        let relay_session = session_id.to_string();
        tokio::spawn(async move {
            while let Some(ev) = relay_rx.recv().await {
                if !is_current_launch(&launches, &relay_session, generation) {
                    break;
                }
                if let HookEvent::AgentThreadId { thread_id, .. } = &ev {
                    bind_if_current(
                        &tails,
                        &launches,
                        &bound,
                        &relay_session,
                        generation,
                        thread_id,
                    );
                    let root = sessions_root.clone();
                    let id = thread_id.clone();
                    if let Ok(Some(path)) =
                        tokio::task::spawn_blocking(move || rollout_path_of(&root, &id)).await
                    {
                        bind_rollout_if_current(
                            &tails,
                            &launches,
                            &rollouts,
                            &relay_session,
                            generation,
                            path,
                        );
                    }
                }
                if sink.send(ev).is_err() {
                    break;
                }
            }
        });

        let bound_for_taken = self.bound_threads.clone();
        let own = session_id.to_string();
        let handle = start_rollout_tail(
            self.config_root.join("sessions"),
            target.clone(),
            session_id.to_string(),
            now_secs(),
            relay_tx,
            Arc::new(move || threads_bound_by_others(&bound_for_taken, &own)),
            self.probe.lock().clone(),
            PollSchedule::PRODUCTION,
        );
        self.tails.insert(
            session_id.to_string(),
            RunningTail {
                handle,
                generation,
                target,
            },
        );
        Ok(())
    }

    async fn stop_event_pump(&self, session_id: &str) -> Result<(), AdapterError> {
        if let Some((_, running)) = self.tails.remove(session_id) {
            running.handle.cancel().await;
        }
        self.bound_threads.remove(session_id);
        self.bound_rollouts.remove(session_id);
        self.launches.remove(session_id);
        self.session_cwds.remove(session_id);
        Ok(())
    }

    fn install_session_probe(&self, probe: Arc<dyn SessionProbe>) {
        *self.probe.lock() = Some(probe);
    }

    fn installed_session_probe(&self) -> Option<Arc<dyn SessionProbe>> {
        self.probe.lock().clone()
    }

    fn bound_rollout_path(&self, session_id: &str) -> Option<PathBuf> {
        self.bound_rollouts.get(session_id).map(|p| p.clone())
    }

    fn resume_traits(&self) -> ResumeTraits {
        ResumeTraits {
            takes_launch_prompt: false,
            agent_revive_needs_stored_id: true,
        }
    }

    async fn apply_theme(&self, palette: &ThemePalette) -> Result<(), AdapterError> {
        let path = self.config_root.join("config.toml");
        let theme_name = derive_codex_theme(palette);
        upsert_codex_tui_theme(&path, theme_name).await?;
        Ok(())
    }
}

/// Map nergal's light/dark variant to a codex `tui.theme` name. Codex
/// today exposes a single syntax theme name (`monochrome`) regardless of
/// variant — known limitation, documented in the spec delta. Returning a
/// constant lets the mapping evolve when codex CLI widens its theme keys.
fn derive_codex_theme(_palette: &ThemePalette) -> &'static str {
    "monochrome"
}

/// Upsert `[tui] theme = "<value>"` in `path`, preserving every other
/// table, key, comment and whitespace. Creates the file when missing.
async fn upsert_codex_tui_theme(path: &Path, value: &str) -> Result<(), AdapterError> {
    let raw = match tokio::fs::read_to_string(path).await {
        Ok(s) => s,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(AdapterError::Io(e)),
    };
    let mut doc: toml_edit::DocumentMut = raw
        .parse()
        .map_err(|e: toml_edit::TomlError| AdapterError::Transport(anyhow::anyhow!(e)))?;
    let tui = doc
        .entry("tui")
        .or_insert(toml_edit::Item::Table(toml_edit::Table::new()));
    let tui_table = tui
        .as_table_mut()
        .ok_or_else(|| AdapterError::Transport(anyhow::anyhow!("[tui] is not a TOML table")))?;
    tui_table["theme"] = toml_edit::value(value);
    write_atomic(path, doc.to_string().as_bytes()).await?;
    Ok(())
}

/// Best-effort read of Codex's per-project trust state. Codex stores trust
/// in `~/.codex/config.toml` or a project-specific file; the exact format
/// shifts between versions. Returns `None` when the bit is unknown so the
/// UI shows a neutral state rather than asserting one way or the other.
async fn read_trust_for_cwd() -> Option<bool> {
    let home = dirs::home_dir()?;
    let trust_file = home.join(".codex").join("trust.json");
    if !trust_file.exists() {
        return None;
    }
    let content = tokio::fs::read_to_string(&trust_file).await.ok()?;
    let trust: serde_json::Value = serde_json::from_str(&content).ok()?;
    let cwd = std::env::current_dir().ok()?.display().to_string();
    trust.get(&cwd).and_then(|v| v.as_bool()).or(Some(false))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn context_injection_tier_is_prompt_preamble() {
        assert_eq!(
            CodexAdapter::new().context_injection(),
            ContextInjection::PromptPreamble
        );
    }

    #[test]
    fn capabilities_match_codex_design() {
        let a = CodexAdapter::new();
        let caps = a.capabilities().flags;
        assert!(!caps.contains(AgentCapability::PLAN_REVIEW));
        assert!(caps.contains(AgentCapability::ASK_USER_BLOCKING));
        assert!(caps.contains(AgentCapability::TASK_LIST));
        assert!(!caps.contains(AgentCapability::ANNOTATIONS_INJECT));
        assert!(caps.contains(AgentCapability::SESSION_RESUME));
    }

    #[test]
    fn id_and_display_name_are_stable() {
        let a = CodexAdapter::new();
        assert_eq!(a.id().as_str(), "codex");
        assert_eq!(a.display_name(), "Codex");
    }

    #[test]
    fn transport_targets_codex_hooks_json() {
        let a = CodexAdapter::new();
        match a.transport() {
            Transport::FileHooks {
                settings_path,
                hook_event_names,
            } => {
                assert!(settings_path.ends_with(".codex/hooks.json"));
                assert!(hook_event_names.contains(&"PreToolUse"));
            }
            other => panic!("expected FileHooks, got {other:?}"),
        }
    }

    #[test]
    fn requires_nergal_setup_is_true_for_codex() {
        let a = CodexAdapter::new();
        assert!(a.requires_nergal_setup());
    }

    fn sample_palette() -> ThemePalette {
        ThemePalette {
            id: "v11-tokyo-night".into(),
            is_dark: true,
            surface: "#1a1b26".into(),
            foreground: "#c0caf5".into(),
            card: "#16161e".into(),
            secondary: "#24283b".into(),
            muted_foreground: "#7a88cf".into(),
            border: "rgba(255,255,255,0.08)".into(),
            accent: "#7aa2f7".into(),
        }
    }

    #[tokio::test]
    async fn apply_theme_writes_tui_theme_key() {
        let root = tempfile::tempdir().unwrap();
        let adapter = CodexAdapter::with_config_root(root.path().to_path_buf());
        adapter.apply_theme(&sample_palette()).await.unwrap();
        let raw = tokio::fs::read_to_string(root.path().join("config.toml"))
            .await
            .unwrap();
        let parsed: toml_edit::DocumentMut = raw.parse().unwrap();
        assert_eq!(parsed["tui"]["theme"].as_str(), Some("monochrome"));
    }

    #[tokio::test]
    async fn apply_theme_preserves_other_config_keys() {
        let root = tempfile::tempdir().unwrap();
        tokio::fs::create_dir_all(root.path()).await.unwrap();
        tokio::fs::write(
            root.path().join("config.toml"),
            br#"# user-managed
model = "gpt-5-codex"

[mcp_servers.foo]
command = "/usr/bin/foo"
"#,
        )
        .await
        .unwrap();
        let adapter = CodexAdapter::with_config_root(root.path().to_path_buf());
        adapter.apply_theme(&sample_palette()).await.unwrap();
        let raw = tokio::fs::read_to_string(root.path().join("config.toml"))
            .await
            .unwrap();
        let parsed: toml_edit::DocumentMut = raw.parse().unwrap();
        assert_eq!(parsed["model"].as_str(), Some("gpt-5-codex"));
        assert_eq!(
            parsed["mcp_servers"]["foo"]["command"].as_str(),
            Some("/usr/bin/foo")
        );
        assert_eq!(parsed["tui"]["theme"].as_str(), Some("monochrome"));
        assert!(raw.contains("# user-managed"), "leading comment preserved");
    }

    #[tokio::test]
    async fn apply_theme_creates_missing_config_file() {
        let root = tempfile::tempdir().unwrap();
        let adapter = CodexAdapter::with_config_root(root.path().to_path_buf());
        let path = root.path().join("config.toml");
        assert!(!path.exists());
        adapter.apply_theme(&sample_palette()).await.unwrap();
        let raw = tokio::fs::read_to_string(&path).await.unwrap();
        assert!(raw.contains("[tui]"));
        assert!(raw.contains("theme = \"monochrome\""));
    }

    fn args(resume: Option<&str>, preset: crate::models::PermissionPreset) -> Vec<String> {
        codex_args(resume, preset, Some("codex-cli 0.172.0"))
    }

    fn strings(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn every_resume_form_carries_no_daemon_first() {
        use crate::models::PermissionPreset::Default;
        assert_eq!(args(None, Default), strings(&["--no-daemon"]));
        assert_eq!(
            args(Some("continue"), Default),
            strings(&["--no-daemon", "resume", "--last"])
        );
        assert_eq!(
            args(Some("resume_pick"), Default),
            strings(&["--no-daemon", "resume"])
        );
        assert_eq!(
            args(Some("abc-uuid"), Default),
            strings(&["--no-daemon", "resume", "abc-uuid"])
        );
    }

    #[test]
    fn permission_presets_keep_their_flags_after_no_daemon() {
        use crate::models::PermissionPreset::{AcceptEdits, Bypass};
        assert_eq!(
            args(None, AcceptEdits),
            strings(&[
                "--no-daemon",
                "--ask-for-approval",
                "never",
                "--sandbox",
                "workspace-write"
            ])
        );
        assert_eq!(
            args(None, Bypass),
            strings(&["--no-daemon", "--dangerously-bypass-approvals-and-sandbox"])
        );
    }

    #[test]
    fn a_resume_ignores_the_permission_preset() {
        use crate::models::PermissionPreset::Bypass;
        assert_eq!(
            args(Some("continue"), Bypass),
            strings(&["--no-daemon", "resume", "--last"])
        );
    }

    #[test]
    fn a_codex_older_than_the_flag_gets_no_no_daemon() {
        use crate::models::PermissionPreset::{AcceptEdits, Default};
        let old = Some("codex-cli 0.155.1");
        assert_eq!(codex_args(None, Default, old), Vec::<String>::new());
        assert_eq!(
            codex_args(Some("continue"), Default, old),
            strings(&["resume", "--last"])
        );
        assert_eq!(
            codex_args(None, AcceptEdits, old),
            strings(&[
                "--ask-for-approval",
                "never",
                "--sandbox",
                "workspace-write"
            ])
        );
    }

    #[test]
    fn the_first_release_with_the_flag_and_an_unknown_version_get_it() {
        use crate::models::PermissionPreset::Default;
        let flag = strings(&["--no-daemon"]);
        assert_eq!(codex_args(None, Default, Some("codex-cli 0.156.0")), flag);
        assert_eq!(codex_args(None, Default, None), flag);
    }

    #[test]
    fn spawn_keeps_the_launch_prompt_out_of_args_and_carries_it_only_on_fresh_launch() {
        let Ok(binary) = which::which("codex") else {
            return;
        };
        let a = CodexAdapter::new();
        let cwd = std::path::Path::new("/tmp");
        let mk = |resume: Option<&'static str>| SpawnContext {
            session_id: "s",
            cwd,
            resume_from: resume,
            initial_prompt: Some("do the thing"),
            injected_context: Some("# ctx"),
            launch_options: None,
            session_name: None,
        };
        let fresh = a.spawn(&mk(None)).unwrap();
        assert_eq!(fresh.binary, binary);
        assert_eq!(
            fresh.prompt,
            Some(crate::agents::LaunchPrompt {
                text: "# ctx\n\ndo the thing".to_string(),
                attach: crate::agents::PromptAttach::AfterDoubleDash,
            })
        );
        assert!(
            fresh.args.ends_with(&strings(&["--no-daemon"])),
            "{:?}",
            fresh.args
        );
        assert_eq!(a.spawn(&mk(Some("continue"))).unwrap().prompt, None);
    }
}

#[cfg(test)]
#[path = "adapter_launch_tests.rs"]
mod launch_tests;

#[cfg(test)]
#[path = "adapter_transport_tests.rs"]
mod transport_tests;

#[cfg(test)]
#[path = "adapter_generation_tests.rs"]
mod generation_tests;

#[cfg(test)]
#[path = "adapter_rollout_path_tests.rs"]
mod rollout_path_tests;
