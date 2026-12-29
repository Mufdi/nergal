use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, RwLock};

use serde::{Deserialize, Serialize};

fn default_notice_corner() -> String {
    "bottom-right".into()
}

fn default_notice_corner_browser() -> String {
    "bottom-left".into()
}

fn default_true() -> bool {
    true
}

fn default_terminal_font_size() -> u16 {
    13
}

fn default_panel_text_scale() -> u16 {
    100
}

/// A hand-edited value serde would reject fails the whole file, which resets every setting.
fn lenient_size<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
    (min, max): (u16, u16),
    fallback: u16,
) -> Result<u16, D::Error> {
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(value.as_f64().map_or(fallback, |number| {
        number.round().clamp(min.into(), max.into()) as u16
    }))
}

fn lenient_terminal_font_size<'de, D: serde::Deserializer<'de>>(d: D) -> Result<u16, D::Error> {
    lenient_size(d, (8, 32), default_terminal_font_size())
}

fn lenient_panel_text_scale<'de, D: serde::Deserializer<'de>>(d: D) -> Result<u16, D::Error> {
    lenient_size(d, (80, 160), default_panel_text_scale())
}

fn default_keyboard_ownership() -> String {
    "nergal".to_string()
}

/// Platform-appropriate default interactive shell for a fresh config. POSIX
/// reads `$SHELL`; Windows has no `$SHELL`, so an older build's hardcoded
/// `/bin/bash` left the PTY unable to spawn (os error 3) — default to
/// PowerShell, which ships on every Windows 10/11.
pub fn default_shell() -> String {
    #[cfg(unix)]
    {
        std::env::var("SHELL").unwrap_or_else(|_| "/bin/bash".to_string())
    }
    #[cfg(windows)]
    {
        "powershell.exe".to_string()
    }
    #[cfg(not(any(unix, windows)))]
    {
        "/bin/sh".to_string()
    }
}

/// Shell family for syntax-sensitive input (the agent boot command typed into
/// the PTY). The command separator + quoting + submit key differ per family, so
/// nothing shell-specific may be hardcoded — `shell_kind` detects it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ShellKind {
    /// bash / zsh / sh / fish — `&&` chaining, `'…'` POSIX quoting.
    Posix,
    /// Windows PowerShell 5.1 (`powershell.exe`) + PowerShell 7 (`pwsh`). `&&` is
    /// invalid in 5.1; `;` sequences, `& '…'` calls a program by path.
    PowerShell,
    /// `cmd.exe` — `&&` chaining, `"…"` quoting, `cd /d`.
    Cmd,
}

/// Classify a shell binary path into its [`ShellKind`] by basename. Unknown
/// shells default to POSIX (the broadest interactive grammar).
pub fn shell_kind(shell: &str) -> ShellKind {
    let base = Path::new(shell)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match base.as_str() {
        "powershell" | "pwsh" => ShellKind::PowerShell,
        "cmd" => ShellKind::Cmd,
        _ => ShellKind::Posix,
    }
}

/// Resolve the shell binary + launch args for an interactive PTY from the user's
/// configured `default_shell`. POSIX shells get a login flag; on Windows a stale
/// `/bin/…` value (persisted by builds whose default was hardcoded to bash) is
/// ignored in favour of PowerShell, and `-l` (a bash/zsh flag PowerShell rejects)
/// is dropped — PowerShell gets `-NoLogo` instead, cmd.exe gets nothing.
pub fn resolve_pty_shell(configured: &str) -> (String, Vec<String>) {
    #[cfg(unix)]
    {
        let shell = if configured.is_empty() {
            default_shell()
        } else {
            configured.to_string()
        };
        (shell, vec!["-l".to_string()])
    }
    #[cfg(windows)]
    {
        // A configured value counts only if it's a real Windows shell, not a
        // POSIX path inherited from a build that defaulted to `/bin/bash`.
        let shell = if configured.is_empty() || configured.starts_with('/') {
            default_shell()
        } else {
            configured.to_string()
        };
        let args = if shell_kind(&shell) == ShellKind::PowerShell {
            vec!["-NoLogo".to_string()]
        } else {
            Vec::new()
        };
        (shell, args)
    }
    #[cfg(not(any(unix, windows)))]
    {
        let shell = if configured.is_empty() {
            default_shell()
        } else {
            configured.to_string()
        };
        (shell, Vec::new())
    }
}

/// Map legacy theme ids ("dark"/"light") to the namespaced ones used by the
/// theme registry. Unknown / new theme ids pass through unchanged so the
/// frontend (`normalizeThemeId` in `lib/themes.ts`) is the single source of
/// truth for the registry — adding a theme there should not require Rust
/// changes here.
fn normalize_theme_mode(value: &str) -> String {
    match value {
        "" | "dark" => "v1-dark".to_string(),
        "light" => "v1-light".to_string(),
        other => other.to_string(),
    }
}

/// Application configuration with persistence support.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub claude_binary: String,
    pub transcripts_directory: PathBuf,
    pub hook_socket_path: PathBuf,
    pub default_shell: String,
    pub theme_mode: String,
    pub preferred_editor: String,
    /// Render the radial dot-grid texture behind the left sidebar islands.
    /// Disable for plainer surfaces in mono / brutalist themes.
    #[serde(default)]
    pub sidebar_dot_grid: bool,
    /// When true, panel focus is communicated as a brief accent-color pulse
    /// that fades out (legacy v3-ux behavior). When false (default), the
    /// active panel keeps a permanent accent border (Omarchy-style).
    #[serde(default)]
    pub panel_focus_pulse: bool,
    /// When true, an accent-color glow halo wraps the active panel borders.
    /// Off by default — opt-in for users who want the Hyprland-y emphasis.
    #[serde(default)]
    pub panel_glow: bool,
    /// When true, toasts carry the accent border of the active panel.
    #[serde(default = "default_true")]
    pub toast_accent_border: bool,
    /// Only gates the automatic start of the PR review guide: consent to send code stays with
    /// the checks of `summary`. Frontend-owned.
    #[serde(default = "default_true")]
    pub pr_guide_auto: bool,
    /// Path where scratchpad notes (`.md` files) live. Defaults to
    /// `~/.config/nergal/scratchpad/`. Can be changed at runtime via
    /// `scratchpad_set_path`; the new value is persisted here.
    #[serde(default)]
    pub scratchpad_path: Option<PathBuf>,
    /// Global default agent for new sessions. When `None`, the picker falls
    /// back to `AgentRegistry::priority_list()` (CC > Codex > OpenCode > Pi).
    /// Stored as the agent's string id (e.g. "claude-code").
    #[serde(default)]
    pub default_agent: Option<String>,
    /// Per-project default agent overrides. Keyed by canonicalized
    /// repository path; lookup priority is
    /// `agent_overrides[project] > default_agent > priority_list`.
    /// Paths are canonicalized via [`Config::canonicalize_project_path`] on
    /// both write and read so symlinks / `.` segments / trailing slashes
    /// don't produce phantom entries.
    #[serde(default)]
    pub agent_overrides: HashMap<String, String>,
    /// User-defined themes forked from a builtin base. Override accent
    /// color and font stacks while inheriting the base's surface tokens
    /// (background, card, border, etc.) via `data-theme=<base_id>`.
    #[serde(default)]
    pub custom_themes: Vec<CustomTheme>,
    /// ClickUp mirror poll cadence in seconds. `None` → 45s default; the
    /// poller floors it at 10s to protect the API rate budget.
    #[serde(default)]
    pub clickup_poll_interval_secs: Option<u64>,
    /// Linear mirror poll cadence in seconds. `None` → 45s default; floored at
    /// 10s. Backend-owned (see commands::BACKEND_OWNED_CONFIG_KEYS).
    #[serde(default)]
    pub linear_poll_interval_secs: Option<u64>,
    /// Linear poll window in days. `None`/0 → no window: sync ALL issues in the
    /// selected teams (team selection bounds the volume; matches ClickUp's
    /// "all per space"). A positive value bounds the scope to issues updated
    /// within the window (∪ the viewer's own), aging out older non-mine issues —
    /// for a workspace with very large teams. Backend-owned.
    #[serde(default)]
    pub linear_active_window_days: Option<u64>,
    /// Default Linear panel view applied on first open: "mine" | "state" |
    /// "project" | "assignee" | "cycle". `None`/unknown → "mine" (legacy
    /// behavior). Frontend-owned (round-trips through get_config/save_config).
    #[serde(default)]
    pub linear_default_view: Option<String>,
    /// Default ClickUp panel view applied on first open: "mine" | "status" |
    /// "list" | "assignee". `None`/unknown → "mine". Frontend-owned.
    #[serde(default)]
    pub clickup_default_view: Option<String>,
    /// User keymap overrides, keyed by `ShortcutAction.id` (e.g. "new-session")
    /// → keys string in the registry format (e.g. "ctrl+alt+n"). The frontend
    /// dispatcher resolves override-over-default; the command palette renders
    /// the effective keys. Locked shortcuts (command-palette / focus-terminal /
    /// session-1..9) are ignored even if present. This struct only persists the
    /// map verbatim — validation (collisions, reserved combos) lives frontend.
    #[serde(default)]
    pub keymap_overrides: HashMap<String, String>,
    /// Enable the MCP daemon that exposes the live session directory to agents
    /// over the dedicated socket. Default **off** until the user knowingly
    /// opts into the global-read-within-uid posture (design Decision 8). When
    /// off, the daemon still binds but `tools/call` returns `mcp_disabled`.
    #[serde(default)]
    pub mcp_server_enabled: bool,
    /// Opt-in AI session summaries (phase 6). Off by default; see
    /// [`SummaryConfig`]. The backend is a single enum, so the two active
    /// modes are structurally mutually exclusive — the Settings UI surfaces
    /// them as two switches but only one value is ever persisted.
    #[serde(default)]
    pub summary: SummaryConfig,
    /// Cross-session agent-to-agent messaging (cross-session-messaging). The
    /// `enabled` kill-switch gates ALL delivery (PTY wake + Stop emit) and is
    /// default off — a halt switch for a critical-tier autonomous PTY-injecting
    /// router. Backend-owned (the `enabled` toggle goes through
    /// `cross_session_set_enabled`; the tuning fields are config-file only).
    #[serde(default)]
    pub cross_session: CrossSessionConfig,
    /// Agent-spawned worktree sessions (agent-spawned-worktrees). An agent may
    /// REQUEST a worktree session; a mandatory, structurally un-bypassable human
    /// gate approves it. The `enabled` kill-switch is default off — the most
    /// resource-sensitive capability of the MCP set. Backend-owned (the toggle
    /// goes through `agent_worktrees_set_enabled`; tuning fields are file-only).
    #[serde(default)]
    pub agent_spawned_worktrees: AgentWorktreesConfig,
    /// Which side wins `scope: "app"` shortcuts when focus is in the
    /// terminal/quake zone: "nergal" (claims them globally, default) or
    /// "agent" (yields to the agent CLI). Frontend-owned — must NOT be added
    /// to `commands::BACKEND_OWNED_CONFIG_KEYS`, or `save_config` would strip
    /// it on every write from Settings → Keymap.
    #[serde(default = "default_keyboard_ownership")]
    pub keyboard_ownership: String,
    /// Linear panel: workflow state names hidden by the state filter.
    /// Frontend-owned. Lives here and not in localStorage because WebKitGTK
    /// flushes localStorage lazily, so a quit right after a change lost it.
    #[serde(default)]
    pub linear_hidden_states: Vec<String>,
    /// Linear panel: folded group and sub-group keys. Frontend-owned, same
    /// reason as `linear_hidden_states`.
    #[serde(default)]
    pub linear_collapsed_groups: Vec<String>,
    /// Linear panel: whether completed/canceled issues show. Frontend-owned,
    /// same reason as `linear_hidden_states`; defaults on so configs written
    /// before this field existed keep showing them.
    #[serde(default = "default_true")]
    pub linear_show_completed: bool,
    /// Frontend-owned, same reason as `linear_hidden_states`.
    #[serde(default)]
    pub linear_show_vault: bool,
    /// Frontend-owned, same reason as `linear_hidden_states`.
    #[serde(default)]
    pub reading_mode_terminal: bool,
    #[serde(default)]
    pub reading_mode_markdown: bool,
    /// Defaults on so configs written before this field existed keep
    /// full-width tables.
    #[serde(default = "default_true")]
    pub reading_mode_full_width_tables: bool,
    /// Frontend-owned, same reason as `linear_hidden_states`.
    #[serde(
        default = "default_terminal_font_size",
        deserialize_with = "lenient_terminal_font_size"
    )]
    pub terminal_font_size: u16,
    #[serde(
        default = "default_panel_text_scale",
        deserialize_with = "lenient_panel_text_scale"
    )]
    pub panel_text_scale: u16,
    /// Sets `CLAUDE_CODE_DISABLE_AGENT_VIEW`; defaults on so configs written
    /// before this field existed get the behavior.
    #[serde(default = "default_true")]
    pub claude_keep_sessions_in_terminal: bool,
    #[serde(default)]
    pub notification_level: NotificationLevel,
    // Strings, not an enum: a typo in one corner must not make the whole config unreadable.
    #[serde(default = "default_notice_corner")]
    pub notice_corner: String,
    #[serde(default = "default_notice_corner_browser")]
    pub notice_corner_browser: String,
    /// Backend-owned: written only by `agent_control_set` and `agent-control.set`.
    #[serde(default)]
    pub agent_control: AgentControlConfig,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AgentControlConfig {
    pub enabled: bool,
    pub free_mode: bool,
}

impl AgentControlConfig {
    /// Free mode stored next to a disabled agent control (an older config) has no effect, so
    /// it must not count as already on.
    pub fn effective_free_mode(self) -> bool {
        self.enabled && self.free_mode
    }

    /// Free mode is only meaningful while agent control is on: turning agent control off
    /// also turns free mode off, so turning it back on never silently restores free mode.
    pub fn after_set(self, enabled: Option<bool>, free_mode: Option<bool>) -> Self {
        let enabled_next = enabled.unwrap_or(self.enabled);
        let carried_free = self.free_mode && self.enabled && enabled_next;
        Self {
            enabled: enabled_next,
            free_mode: free_mode.unwrap_or(carried_free),
        }
    }
}

pub type ConfigNotifier = Arc<dyn Fn(&Config, u64) + Send + Sync>;

#[derive(Clone)]
pub struct ConfigHandle {
    pub path: PathBuf,
    pub notify: ConfigNotifier,
}

impl ConfigHandle {
    pub fn app() -> Self {
        Self {
            path: Config::config_path(),
            notify: Arc::new(global_notify),
        }
    }

    pub fn for_tests(path: PathBuf, notify: ConfigNotifier) -> Self {
        Self { path, notify }
    }

    pub fn load_read_only(&self) -> Config {
        Config::load_read_only_from(&self.path)
    }

    pub fn update<T>(&self, f: impl FnOnce(&mut Config) -> Result<T, String>) -> Result<T, String> {
        Config::update_at(&self.path, &*self.notify, f)
    }
}

static WRITE_LOCK: Mutex<()> = Mutex::new(());
static REV: AtomicU64 = AtomicU64::new(0);
static LISTENER: RwLock<Option<ConfigNotifier>> = RwLock::new(None);

fn lock_writes() -> MutexGuard<'static, ()> {
    WRITE_LOCK.lock().unwrap_or_else(PoisonError::into_inner)
}

fn global_notify(cfg: &Config, rev: u64) {
    let listener = LISTENER
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    if let Some(listener) = listener {
        listener(cfg, rev);
    }
}

pub fn set_change_listener(listener: Option<ConfigNotifier>) {
    *LISTENER.write().unwrap_or_else(PoisonError::into_inner) = listener;
}

/// Tuning + kill-switch for agent-spawned worktree sessions. All fields have
/// explicit defaults; the request timeout is clamped at use-time to a 24h cap.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentWorktreesConfig {
    /// Master kill-switch. Off → `create_worktree_session` returns `disabled`
    /// and enqueues nothing. Default off.
    #[serde(default)]
    pub enabled: bool,
    /// How long a request waits at the gate before the sweeper atomically purges
    /// it as `timed_out`. Default ~1h; clamped to [60s, 24h] at use-time.
    #[serde(default = "default_worktree_request_timeout_secs")]
    pub request_timeout_secs: u64,
    /// Per-session cap on concurrent pending requests (keeps the gate usable).
    #[serde(default = "default_max_pending_per_session")]
    pub max_pending_per_session: u32,
    /// Cap on the worktrees of a workspace. At the cap an agent's create is
    /// refused or waits in the gate, which only warns the human. 0 → no cap.
    #[serde(default)]
    pub soft_worktree_cap: u32,
}

fn default_worktree_request_timeout_secs() -> u64 {
    3600
}
fn default_max_pending_per_session() -> u32 {
    3
}

impl Default for AgentWorktreesConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            request_timeout_secs: default_worktree_request_timeout_secs(),
            max_pending_per_session: default_max_pending_per_session(),
            soft_worktree_cap: 0,
        }
    }
}

/// Tuning + kill-switch for cross-session messaging. All fields have explicit
/// defaults.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CrossSessionConfig {
    /// Master kill-switch. Off → no delivery of any kind. Default off.
    #[serde(default)]
    pub enabled: bool,
    /// Reach hop cap: how many NEW participants a thread may pull in (A→B→C→D).
    /// A reply between existing participants does not count against this.
    #[serde(default = "default_max_hops")]
    pub max_hops: u32,
    /// Seconds a thread may sit without a new message before the deadline sweeper closes it.
    #[serde(default = "default_deadline_secs")]
    pub deadline_secs: u64,
}

fn default_max_hops() -> u32 {
    4
}
fn default_deadline_secs() -> u64 {
    3600
}

const LEGACY_DEADLINE_SECS: u64 = 1800;

impl Default for CrossSessionConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            max_hops: default_max_hops(),
            deadline_secs: default_deadline_secs(),
        }
    }
}

/// Which inference backend produces session summaries. The variants are
/// mutually exclusive by construction (a single enum value), enforcing the
/// "never both at once" invariant without any cross-field validation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SummaryBackend {
    /// No transcript read, no model invoked, no summary produced. A fully
    /// supported steady state, not a degraded one.
    #[default]
    Off,
    /// Headless agent CLI (`<cmd> -p <prompt>`) on the user's subscription —
    /// no API key. Summarization consumes the user's subscription quota.
    AgentCli,
    /// Provider-agnostic OpenAI-compatible HTTP endpoint. The key lives in the
    /// OS keyring, never in this struct.
    ApiKey,
}

/// Configuration for opt-in AI session summaries (phase 6). The API key is
/// deliberately absent — it is stored in the OS keyring, never serialized
/// here. Per-project opt-out lets a user enable summaries globally yet exclude
/// specific repositories.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SummaryConfig {
    #[serde(default)]
    pub backend: SummaryBackend,
    /// Agent-CLI mode: the headless command to invoke (default `claude`, run
    /// as `<cmd> -p <prompt>`). Lets a non-Claude CLI be substituted.
    #[serde(default)]
    pub agent_command: Option<String>,
    /// API-key mode: provider-agnostic OpenAI-compatible base URL.
    #[serde(default)]
    pub api_base_url: Option<String>,
    /// API-key mode: model id (e.g. `gpt-4o-mini`).
    #[serde(default)]
    pub api_model: Option<String>,
    /// Language the markdown views are translated into; empty means Spanish.
    #[serde(default)]
    pub translation_language: Option<String>,
    /// Canonicalized project paths where summaries are disabled even when a
    /// backend is enabled globally (per-project override).
    #[serde(default)]
    pub disabled_projects: Vec<String>,
    /// Days a non-live session stays visible in the MCP directory and remains
    /// summarizable on demand (Revision 1). `0` means live-only. Backend-owned
    /// (inside `summary`, discarded from the frontend save payload).
    #[serde(default = "default_history_window_days")]
    pub history_window_days: u64,
}

fn default_history_window_days() -> u64 {
    7
}

impl Default for SummaryConfig {
    fn default() -> Self {
        Self {
            backend: SummaryBackend::default(),
            agent_command: None,
            api_base_url: None,
            api_model: None,
            translation_language: None,
            disabled_projects: Vec::new(),
            history_window_days: default_history_window_days(),
        }
    }
}

/// Custom theme — forked from a builtin via Settings → Appearance →
/// Customize. Inherits surface CSS tokens from `base_id` and overrides
/// the accent + fonts. See `src/lib/themes.ts` for the apply pipeline.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomTheme {
    pub id: String,
    pub label: String,
    pub base_id: String,
    pub primary: String,
    pub fonts: CustomThemeFonts,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomThemeFonts {
    pub interface: String,
    pub terminal: String,
    pub markdown: String,
}

/// Which desktop notifications Nergal sends. Unknown values read as `Waiting`
/// so a config written by a newer build never disables notifications.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum NotificationLevel {
    All,
    #[default]
    Waiting,
    None,
}

impl<'de> Deserialize<'de> for NotificationLevel {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let raw = serde_json::Value::deserialize(d)?;
        Ok(match raw.as_str() {
            Some("all") => Self::All,
            Some("none") => Self::None,
            _ => Self::Waiting,
        })
    }
}

impl Default for Config {
    fn default() -> Self {
        let home = dirs::home_dir().expect("home directory must exist");
        let claude_dir = home.join(".claude");

        Self {
            claude_binary: "claude".into(),
            transcripts_directory: claude_dir.join("projects"),
            hook_socket_path: std::env::temp_dir().join("nergal.sock"),
            default_shell: default_shell(),
            theme_mode: "v1-dark".into(),
            preferred_editor: String::new(),
            sidebar_dot_grid: false,
            panel_focus_pulse: false,
            panel_glow: false,
            toast_accent_border: true,
            pr_guide_auto: true,
            scratchpad_path: None,
            default_agent: None,
            agent_overrides: HashMap::new(),
            custom_themes: Vec::new(),
            clickup_poll_interval_secs: None,
            linear_poll_interval_secs: None,
            linear_active_window_days: None,
            linear_default_view: None,
            clickup_default_view: None,
            keymap_overrides: HashMap::new(),
            mcp_server_enabled: false,
            summary: SummaryConfig::default(),
            cross_session: CrossSessionConfig::default(),
            agent_spawned_worktrees: AgentWorktreesConfig::default(),
            keyboard_ownership: default_keyboard_ownership(),
            linear_hidden_states: Vec::new(),
            linear_collapsed_groups: Vec::new(),
            linear_show_completed: true,
            linear_show_vault: false,
            reading_mode_terminal: false,
            reading_mode_markdown: false,
            reading_mode_full_width_tables: true,
            terminal_font_size: default_terminal_font_size(),
            panel_text_scale: default_panel_text_scale(),
            claude_keep_sessions_in_terminal: true,
            notification_level: NotificationLevel::default(),
            notice_corner: default_notice_corner(),
            notice_corner_browser: default_notice_corner_browser(),
            agent_control: AgentControlConfig::default(),
        }
    }
}

impl Config {
    /// Path to the config file.
    pub(crate) fn config_path() -> PathBuf {
        let config_dir = dirs::config_dir()
            .unwrap_or_else(|| dirs::home_dir().expect("home dir").join(".config"));
        config_dir.join("nergal").join("config.json")
    }

    /// Load config from disk, falling back to defaults. The legacy
    /// `plans_directory` field (removed by `plan-panel-multi-agent`) is
    /// ignored on load via serde's default behavior for unknown fields and
    /// dropped on next save.
    pub fn load() -> Self {
        Self::load_from(&Self::config_path())
    }

    /// Load config from a specific path. A missing file yields defaults
    /// silently; an UNPARSEABLE file (crash-truncated write, hand-edit typo)
    /// is backed up to `<path>.corrupt` before falling back to defaults, so
    /// the next `save()` can't permanently overwrite recoverable settings.
    pub(crate) fn load_from(path: &Path) -> Self {
        let mut cfg: Self = match std::fs::read_to_string(path) {
            Ok(contents) => match serde_json::from_str(&contents) {
                Ok(cfg) => cfg,
                Err(e) => {
                    tracing::error!(
                        path = %path.display(),
                        "config parse failed ({e}); backing up to .corrupt and using defaults",
                    );
                    let backup = path.with_extension("json.corrupt");
                    if let Err(be) = std::fs::copy(path, &backup) {
                        tracing::error!(
                            path = %path.display(),
                            backup = %backup.display(),
                            "failed to back up corrupt config: {be}",
                        );
                    }
                    Self::default()
                }
            },
            Err(_) => Self::default(),
        };
        cfg.theme_mode = normalize_theme_mode(&cfg.theme_mode);
        cfg.migrate_legacy_cross_session_deadline();
        cfg
    }

    /// Same result as [`Self::load`] but never writes: an unparseable file falls
    /// back to defaults without the `.corrupt` backup. For hot paths that only
    /// read one setting and must stay side-effect free.
    pub fn load_read_only() -> Self {
        Self::load_read_only_from(&Self::config_path())
    }

    pub(crate) fn load_read_only_from(path: &Path) -> Self {
        let mut cfg: Self = std::fs::read_to_string(path)
            .ok()
            .and_then(|contents| serde_json::from_str(&contents).ok())
            .unwrap_or_default();
        cfg.theme_mode = normalize_theme_mode(&cfg.theme_mode);
        cfg.migrate_legacy_cross_session_deadline();
        cfg
    }

    /// 1800 was the old default; users never chose it, so it moves to the new
    /// default in memory on every load and is persisted only by a normal save.
    fn migrate_legacy_cross_session_deadline(&mut self) {
        if self.cross_session.deadline_secs == LEGACY_DEADLINE_SECS {
            self.cross_session.deadline_secs = default_deadline_secs();
        }
    }

    pub(crate) fn save_to(&self, path: &Path) -> anyhow::Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(self)?;
        crate::atomic_write::write_atomic(path, json)?;
        Ok(())
    }

    /// Every config write funnels through here: load-change-save under one
    /// process-wide lock, so a concurrent writer can never restore a value
    /// another writer just changed (the kill switch above all). Nothing is
    /// written or announced when `f` fails.
    pub(crate) fn update_at<T>(
        path: &Path,
        notify: &dyn Fn(&Config, u64),
        f: impl FnOnce(&mut Config) -> Result<T, String>,
    ) -> Result<T, String> {
        let _guard = lock_writes();
        let mut cfg = Self::load_from(path);
        let value = f(&mut cfg)?;
        cfg.save_to(path).map_err(|e| format!("{e:#}"))?;
        let rev = REV.fetch_add(1, Ordering::SeqCst) + 1;
        notify(&cfg, rev);
        Ok(value)
    }

    pub fn update<T>(f: impl FnOnce(&mut Config) -> Result<T, String>) -> Result<T, String> {
        Self::update_at(&Self::config_path(), &global_notify, f)
    }

    pub(crate) fn patch_raw_at(
        path: &Path,
        notify: &dyn Fn(&Config, u64),
        f: impl FnOnce(Option<&str>) -> Result<String, String>,
    ) -> Result<(), String> {
        let _guard = lock_writes();
        let raw = match std::fs::read_to_string(path) {
            Ok(text) => Some(text),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => return Err(e.to_string()),
        };
        let patched = f(raw.as_deref())?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        crate::atomic_write::write_atomic(path, patched).map_err(|e| e.to_string())?;
        let rev = REV.fetch_add(1, Ordering::SeqCst) + 1;
        notify(&Self::load_read_only_from(path), rev);
        Ok(())
    }

    pub fn patch_raw(f: impl FnOnce(Option<&str>) -> Result<String, String>) -> Result<(), String> {
        Self::patch_raw_at(&Self::config_path(), &global_notify, f)
    }

    /// Reading the rev under the write lock pairs it with a config no newer
    /// than the rev, so the frontend can order a snapshot against events.
    pub(crate) fn snapshot_at(path: &Path) -> (u64, Config) {
        let _guard = lock_writes();
        (REV.load(Ordering::SeqCst), Self::load_read_only_from(path))
    }

    pub fn snapshot() -> (u64, Config) {
        Self::snapshot_at(&Self::config_path())
    }

    /// Canonicalize a project path so [`Self::agent_overrides`] is keyed
    /// consistently regardless of how the caller spells the path. Uses
    /// `dunce::canonicalize` (cross-platform; on Windows avoids extended
    /// `\\?\` prefixes). For non-existent paths, returns the lossy display
    /// string as a stable fallback so config writes don't fail when a path
    /// briefly disappears (e.g. mid-checkout).
    pub fn canonicalize_project_path(p: &Path) -> String {
        match dunce::canonicalize(p) {
            Ok(canonical) => canonical.display().to_string(),
            Err(_) => p.display().to_string(),
        }
    }

    /// Resolve which agent to use for a project. Implements the documented
    /// priority: `agent_overrides[project] > default_agent > registry default`.
    /// Returns `None` if neither config nor caller fallback resolved one.
    pub fn resolve_agent_for_project(&self, project_path: &Path) -> Option<String> {
        let key = Self::canonicalize_project_path(project_path);
        self.agent_overrides
            .get(&key)
            .cloned()
            .or_else(|| self.default_agent.clone())
    }

    /// The one place a configured agent id becomes the agent that launches: a stale or
    /// malformed id falls through to Claude Code, so the escalation check, the gate and the
    /// executor never disagree about which agent a request runs.
    pub fn resolve_agent_id_for_project(&self, project_path: &Path) -> crate::agents::AgentId {
        self.resolve_agent_for_project(project_path)
            .and_then(|configured| crate::agents::AgentId::new(&configured).ok())
            .unwrap_or_else(crate::agents::AgentId::claude_code)
    }

    /// Effective summary backend for a project, applying the per-project
    /// opt-out: returns [`SummaryBackend::Off`] when the global backend is off
    /// OR the project is in `summary.disabled_projects`.
    pub fn effective_summary_backend(&self, project_path: &Path) -> SummaryBackend {
        if self.summary.backend == SummaryBackend::Off {
            return SummaryBackend::Off;
        }
        let key = Self::canonicalize_project_path(project_path);
        if self.summary.disabled_projects.contains(&key) {
            return SummaryBackend::Off;
        }
        self.summary.backend
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linear_panel_prefs_round_trip() {
        let base = Config {
            linear_hidden_states: vec!["done".into(), "canceled".into()],
            linear_collapsed_groups: vec!["state:abc".into(), "p1|state:todo".into()],
            ..Config::default()
        };
        let back: Config = serde_json::from_str(&serde_json::to_string(&base).unwrap()).unwrap();
        assert_eq!(back.linear_hidden_states, base.linear_hidden_states);
        assert_eq!(back.linear_collapsed_groups, base.linear_collapsed_groups);
    }

    #[test]
    fn config_without_linear_panel_prefs_defaults_to_empty() {
        let mut v = serde_json::to_value(Config::default()).unwrap();
        let obj = v.as_object_mut().unwrap();
        obj.remove("linear_hidden_states");
        obj.remove("linear_collapsed_groups");
        let back: Config = serde_json::from_value(v).unwrap();
        assert!(back.linear_hidden_states.is_empty());
        assert!(back.linear_collapsed_groups.is_empty());
    }

    #[test]
    fn linear_show_completed_defaults_true_when_absent_and_round_trips() {
        let mut v = serde_json::to_value(Config::default()).unwrap();
        v.as_object_mut().unwrap().remove("linear_show_completed");
        let back: Config = serde_json::from_value(v).unwrap();
        assert!(back.linear_show_completed);

        let hidden = Config {
            linear_show_completed: false,
            ..Config::default()
        };
        let back: Config = serde_json::from_str(&serde_json::to_string(&hidden).unwrap()).unwrap();
        assert!(!back.linear_show_completed);
    }

    #[test]
    fn defaults_have_no_agent_preferences() {
        let c = Config::default();
        assert!(c.default_agent.is_none());
        assert!(c.agent_overrides.is_empty());
    }

    #[test]
    fn load_from_valid_file_round_trips() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");
        // A full serialized config — several fields are required (no serde
        // default), so a partial hand-written JSON would itself count as
        // corrupt; round-trip a complete one.
        let base = Config {
            default_agent: Some("codex".to_string()),
            ..Config::default()
        };
        std::fs::write(&path, serde_json::to_string(&base).unwrap()).unwrap();

        let cfg = Config::load_from(&path);
        assert_eq!(cfg.default_agent.as_deref(), Some("codex"));
        assert!(!path.with_extension("json.corrupt").exists());
    }

    #[test]
    fn legacy_config_key_is_ignored() {
        let mut json = serde_json::to_value(Config::default()).unwrap();
        json["terminal_kitty_keyboard"] = serde_json::Value::Bool(true);
        let cfg: Config = serde_json::from_value(json).unwrap();
        assert!(
            !serde_json::to_string(&cfg)
                .unwrap()
                .contains("terminal_kitty_keyboard")
        );
    }

    #[test]
    fn load_from_missing_file_defaults_without_backup() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");

        let cfg = Config::load_from(&path);
        assert!(cfg.default_agent.is_none());
        assert!(!path.with_extension("json.corrupt").exists());
    }

    #[test]
    fn load_from_corrupt_file_backs_up_and_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");
        let corrupt = r#"{"default_agent":"codex",,,"#;
        std::fs::write(&path, corrupt).unwrap();

        let cfg = Config::load_from(&path);
        // Fell back to defaults rather than adopting the broken content.
        assert!(cfg.default_agent.is_none());
        // The original bytes are preserved for recovery, and the source file
        // is left untouched (only the next save() would overwrite it).
        let backup = path.with_extension("json.corrupt");
        assert_eq!(std::fs::read_to_string(&backup).unwrap(), corrupt);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), corrupt);
    }

    #[cfg(unix)]
    #[test]
    fn resolve_pty_shell_unix_keeps_configured_and_login_flag() {
        let (shell, args) = resolve_pty_shell("/usr/bin/fish");
        assert_eq!(shell, "/usr/bin/fish");
        assert_eq!(args, vec!["-l".to_string()]);
    }

    #[cfg(windows)]
    #[test]
    fn resolve_pty_shell_windows_ignores_stale_posix_default() {
        // A `/bin/bash` value persisted by an older build must not reach the
        // Windows PTY (os error 3) — fall back to PowerShell with `-NoLogo`.
        let (shell, args) = resolve_pty_shell("/bin/bash");
        assert_eq!(shell, "powershell.exe");
        assert_eq!(args, vec!["-NoLogo".to_string()]);
    }

    #[cfg(windows)]
    #[test]
    fn resolve_pty_shell_windows_keeps_real_shell_without_login_flag() {
        let (shell, args) = resolve_pty_shell("cmd.exe");
        assert_eq!(shell, "cmd.exe");
        assert!(args.is_empty());
    }

    #[test]
    fn resolve_returns_override_when_present() {
        let mut c = Config::default();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path();
        let key = Config::canonicalize_project_path(path);
        c.agent_overrides.insert(key, "opencode".into());
        c.default_agent = Some("codex".into());
        assert_eq!(
            c.resolve_agent_for_project(path).as_deref(),
            Some("opencode")
        );
    }

    #[test]
    fn resolve_falls_back_to_default_agent() {
        let c = Config {
            default_agent: Some("codex".into()),
            ..Config::default()
        };
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(
            c.resolve_agent_for_project(dir.path()).as_deref(),
            Some("codex")
        );
    }

    #[test]
    fn resolve_returns_none_when_nothing_configured() {
        let c = Config::default();
        let dir = tempfile::tempdir().unwrap();
        assert!(c.resolve_agent_for_project(dir.path()).is_none());
    }

    #[test]
    fn canonicalize_handles_nonexistent_paths() {
        let phantom = Path::new("/definitely/does/not/exist/and/should/stay/string");
        let s = Config::canonicalize_project_path(phantom);
        assert!(!s.is_empty());
    }

    #[test]
    fn summary_off_by_default() {
        let c = Config::default();
        assert_eq!(c.summary.backend, SummaryBackend::Off);
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(c.effective_summary_backend(dir.path()), SummaryBackend::Off);
    }

    #[test]
    fn summary_per_project_optout_disables() {
        let dir = tempfile::tempdir().unwrap();
        let key = Config::canonicalize_project_path(dir.path());
        let c = Config {
            summary: SummaryConfig {
                backend: SummaryBackend::AgentCli,
                disabled_projects: vec![key],
                ..SummaryConfig::default()
            },
            ..Config::default()
        };
        assert_eq!(c.effective_summary_backend(dir.path()), SummaryBackend::Off);
        let other = tempfile::tempdir().unwrap();
        assert_eq!(
            c.effective_summary_backend(other.path()),
            SummaryBackend::AgentCli
        );
    }

    #[test]
    fn summary_backend_serializes_snake_case() {
        assert_eq!(
            serde_json::to_string(&SummaryBackend::AgentCli).unwrap(),
            "\"agent_cli\""
        );
        assert_eq!(
            serde_json::to_string(&SummaryBackend::ApiKey).unwrap(),
            "\"api_key\""
        );
        assert_eq!(
            serde_json::to_string(&SummaryBackend::Off).unwrap(),
            "\"off\""
        );
    }

    #[test]
    fn canonicalize_resolves_dot_segments() {
        let dir = tempfile::tempdir().unwrap();
        let nested = dir.path().join("sub");
        std::fs::create_dir_all(&nested).unwrap();
        let with_dot = dir.path().join("./sub");
        let resolved_a = Config::canonicalize_project_path(&nested);
        let resolved_b = Config::canonicalize_project_path(&with_dot);
        assert_eq!(resolved_a, resolved_b);
    }
}

#[cfg(test)]
#[path = "config_agent_control_set_tests.rs"]
mod agent_control_set_tests;

#[cfg(test)]
#[path = "config_reading_mode_tests.rs"]
mod reading_mode_tests;

#[cfg(test)]
#[path = "config_keep_sessions_tests.rs"]
mod keep_sessions_tests;

#[cfg(test)]
#[path = "config_read_only_tests.rs"]
mod read_only_tests;

#[cfg(test)]
#[path = "config_cross_session_deadline_tests.rs"]
mod cross_session_deadline_tests;

#[cfg(test)]
#[path = "config_notification_level_tests.rs"]
mod notification_level_tests;

#[cfg(test)]
#[path = "config_notification_level_review_tests.rs"]
mod notification_level_review_tests;

#[cfg(test)]
#[path = "config_agent_control_tests.rs"]
mod agent_control_tests;

#[cfg(test)]
#[path = "config_writers_tests.rs"]
mod writers_tests;

#[cfg(test)]
#[path = "config_text_size_tests.rs"]
mod config_text_size_tests;

#[cfg(test)]
#[path = "config_pr_guide_tests.rs"]
mod pr_guide_setting_tests;
