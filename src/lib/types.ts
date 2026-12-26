export interface PtyOutput {
  id: string;
  data: number[];
}

export interface HookEvent {
  session_id: string;
  nergal_session_id?: string;
  event_type: string;
  tool_name?: string;
  tool_input?: unknown;
  stop_reason?: string;
  transcript_path?: string;
  /// Present on Stop events only (CC v2.1.150+): background tasks / crons still
  /// live when the turn ended. Shapes are CC-defined JSON objects.
  background_tasks?: Record<string, unknown>[];
  session_crons?: Record<string, unknown>[];
  agent_id?: string;
  agent_type?: string;
  agent_message?: string;
  agent_tokens?: number;
  effort_level?: string;
}

export interface Task {
  id: string;
  subject: string;
  description?: string;
  status: "pending" | "in_progress" | "completed";
  active_form?: string;
  blocked_by?: string[];
}

export interface CostSummary {
  input_tokens: number;
  output_tokens: number;
  cache_read: number;
  cache_write: number;
  total_usd: number;
}

export interface Config {
  claude_binary: string;
  transcripts_directory: string;
  hook_socket_path: string;
  default_shell: string;
  theme_mode: string;
  preferred_editor: string;
  sidebar_dot_grid: boolean;
  panel_focus_pulse: boolean;
  panel_glow: boolean;
  claude_keep_sessions_in_terminal: boolean;
  scratchpad_path: string | null;
  default_agent: string | null;
  agent_overrides: Record<string, string>;
  custom_themes: CustomTheme[];
  keymap_overrides: Record<string, string>;
  mcp_server_enabled: boolean;
  /// Cross-session messaging (backend-owned; toggled via cross_session_set_enabled).
  /// Optional because get_config carries it but the frontend never writes it back.
  cross_session?: CrossSessionConfig;
  /// Agent-spawned worktree sessions (backend-owned; toggled via
  /// agent_worktrees_set_enabled). Optional for the same reason.
  agent_spawned_worktrees?: AgentWorktreesConfig;
  /// Default panel view applied on first open (frontend-owned).
  linear_default_view?: string | null;
  clickup_default_view?: string | null;
  /// Gates `scope: "app"` registry entries when focus is in the terminal or
  /// quake zone (frontend-owned; Settings → Keymap, Phase 5). Optional so
  /// the dispatcher's read defaults to "nergal" before Phase 5 lands the
  /// Rust-side default.
  keyboard_ownership?: "nergal" | "agent";
  /// Linear panel state filter and folded groups (frontend-owned; written
  /// per-key by the panel, not through the Settings Save button).
  linear_hidden_states?: string[];
  linear_collapsed_groups?: string[];
  linear_show_completed?: boolean;
  linear_show_vault?: boolean;
  reading_mode_terminal?: boolean;
  reading_mode_markdown?: boolean;
  reading_mode_full_width_tables: boolean;
  terminal_font_size?: number;
  panel_text_scale?: number;
  notification_level?: "all" | "waiting" | "none";
  notice_corner?: string;
  notice_corner_browser?: string;
  /// Backend-owned; toggled via agent_control_set and never written back by Save.
  agent_control?: AgentControlConfig;
}

export interface AgentControlConfig {
  enabled: boolean;
  free_mode: boolean;
}

export interface CrossSessionConfig {
  enabled: boolean;
  max_hops: number;
  deadline_secs: number;
}

export interface AgentWorktreesConfig {
  enabled: boolean;
  request_timeout_secs: number;
  max_pending_per_session: number;
  soft_worktree_cap: number;
}

export interface CustomThemeFonts {
  interface: string;
  terminal: string;
  markdown: string;
}

export interface CustomTheme {
  id: string;
  label: string;
  base_id: string;
  primary: string;
  fonts: CustomThemeFonts;
}

export interface PathValidation {
  exists: boolean;
  is_dir: boolean;
  is_file: boolean;
  is_executable: boolean;
  resolved_path: string | null;
  error: string | null;
}

// ── wezterm-term renderer IPC types (Phase 4) ─────────────────────────

export interface CellSnapshot {
  ch: string;
  fg: [number, number, number, number] | null;
  bg: [number, number, number, number] | null;
  bold: boolean;
  italic: boolean;
  underline: boolean;
  reverse: boolean;
  hyperlink: string | null;
  dim?: boolean;
  strike?: boolean;
  hidden?: boolean;
  underline_style?: "double" | "curly" | "dotted" | "dashed";
  underline_color?: [number, number, number, number];
}

export interface CursorSnapshot {
  x: number;
  y: number;
  visible: boolean;
  shape?: "block" | "underline" | "bar";
  blink?: boolean;
}

export interface ImageRun {
  hash: string;
  col: number;
  span: number;
  u0: number;
  v0: number;
  u1: number;
  v1: number;
  padLeft: number;
  padTop: number;
  padRight: number;
  padBottom: number;
  z: number;
}

export interface GridRow {
  index: number;
  cells: CellSnapshot[];
  images?: ImageRun[];
  wrapped?: boolean;
}

export interface GridUpdate {
  sessionId: string;
  cols: number;
  totalRows: number;
  rows: GridRow[];
  cursor: CursorSnapshot;
  title: string | null;
  scrollOffset: number;
  isAltScreen: boolean;
  mouseTracking: boolean;
  viewportTop: number;
  reflowEpoch: number;
}

export interface SearchSegment {
  stableRow: number;
  startCol: number;
  endCol: number;
}

export interface SearchMatch {
  segments: SearchSegment[];
}

export interface SearchResult {
  matches: SearchMatch[];
  truncated: boolean;
  altScreen: boolean;
  epoch: number;
}

export type ScrollOutcome = "scrolled" | "stale" | "unavailable";

export interface TerminalKeyEvent {
  code: string;
  key: string;
  text?: string;
  ctrl: boolean;
  shift: boolean;
  alt: boolean;
  meta: boolean;
}

export interface SessionInfo {
  id: string;
  active: boolean;
  cwd?: string;
}

export interface WorkspaceInfo {
  path: string;
  name: string;
  sessions: SessionInfo[];
}

export type ApprovalOption =
  | "accept_clear_context"
  | "accept_auto_edits"
  | "accept_manual_edits"
  | { feedback: string };

export type PlanMode = "view" | "edit";

export interface ActivityEntry {
  id: string;
  timestamp: number;
  type: "tool_use" | "file_modified" | "session" | "task" | "plan" | "error" | "subagent";
  message: string;
  detail?: string;
  /// Tool lifecycle: "running" set on PreToolUse, "done" patched on PostToolUse.
  status?: "running" | "done";
  /// Wall-clock pre→post duration, set when the tool completes.
  durationMs?: number;
  /// Files touched by the tool, derived from tool_input (Edit/Write/Read…).
  files?: string[];
  /// Raw tool name (for pre/post pairing, filtering, grouping).
  toolName?: string;
  /// The shell command a Bash tool ran — surfaced so "Bash" isn't opaque.
  /// Kept separate from `detail` (the >50-char "thinking" collapse path).
  command?: string;
  /// Pairs SubagentStart with SubagentStop and marks the Agent tool row it claimed.
  agentId?: string;
  /// Subagent that issued this tool call (payload `agent_id`), so SubagentStop can close its leftovers.
  ownerAgentId?: string;
  /// Subagent type that issued this tool call, shown beside the row.
  ownerLabel?: string;
  /// Context tokens of a finished subagent, from its own transcript.
  tokens?: number;
}

export interface DiffLine {
  type: "addition" | "deletion" | "context";
  content: string;
  line_number?: number;
}

export interface AvailableAgent {
  id: string;
  display_name: string;
  installed: boolean;
  binary_path: string | null;
  config_path: string | null;
  version: string | null;
  capabilities: string[];
  /// Kebab-case permission presets the adapter maps to real CLI flags
  /// ("default", "plan", "accept-edits", "auto", "bypass"). Drives the
  /// launch-options list in the agent picker.
  permission_presets: string[];
  /// Whether the adapter maps `allow_skip_in_cycle` to a real flag (CC
  /// `--allow-dangerously-skip-permissions`).
  allow_skip_cycle_supported: boolean;
}

export interface ThemePalette {
  id: string;
  isDark: boolean;
  surface: string;
  foreground: string;
  card: string;
  secondary: string;
  mutedForeground: string;
  border: string;
  accent: string;
}

export interface PlanSummary {
  name: string;
  path: string;
  modified: number;
}

export type PlanCapabilityWire =
  | { kind: "FileBased"; dir: string; label: string }
  | { kind: "NotApplicable" };

export type SessionPlansResponse =
  | { capability: "FileBased"; dir: string; plans: PlanSummary[] }
  | { capability: "NotApplicable"; plans: PlanSummary[] };

export interface ObsidianConfig {
  vault_root: string | null;
  vault_name: string | null;
  session_log_path: string | null;
  quick_capture_path: string | null;
  moc_path: string | null;
  templates_path: string | null;
  backlinks_enabled: boolean;
  render_wikilinks: boolean;
  /** Vault-relative folder that scopes vault search + the @@ picker. Null/empty = whole vault. */
  search_subdir: string | null;
  /** Vault note paths auto-pinned into every new session in this workspace. */
  default_pinned_note_paths: string[];
}

export type ResolvedObsidianConfig = ObsidianConfig;

export interface HooksStatus {
  registered: boolean;
  settings_path: string;
  binary_on_path: boolean;
}

export interface CodexHooksStatus {
  registered: boolean;
  hooks_path: string;
  binary_on_path: boolean;
  codex_installed: boolean;
  error: string | null;
}

export type TerminalProgressState = "normal" | "error" | "indeterminate" | "paused";

export interface TerminalAlertPayload {
  term_key: string;
  /** Owner session (an aux shell `S1::x1` reports `S1`), never a key for `terminal_*` commands: use `term_key`. */
  session_id: string | null;
  pty_id: string;
  kind: "notify" | "bell";
  title: string | null;
  body: string;
}

export interface TerminalProgressPayload {
  term_key: string;
  session_id: string | null;
  pty_id: string;
  state: TerminalProgressState | null;
  value: number | null;
}
