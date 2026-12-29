#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettableKind {
    Bool,
    String,
    Int,
    IntOrNull,
    Enum(&'static [&'static str]),
    StringOrNull,
    StringList,
}

impl SettableKind {
    pub fn type_name(self) -> &'static str {
        match self {
            Self::Bool => "boolean",
            Self::String => "string",
            Self::Int => "integer",
            Self::IntOrNull => "integer_or_null",
            Self::Enum(_) => "enum",
            Self::StringOrNull => "string_or_null",
            Self::StringList => "string_list",
        }
    }

    pub fn accepts(self, value: &serde_json::Value) -> bool {
        match self {
            Self::Bool => value.is_boolean(),
            Self::String => value.is_string(),
            Self::Int => value.is_i64() || value.is_u64(),
            Self::IntOrNull => value.is_null() || value.is_i64() || value.is_u64(),
            Self::Enum(options) => value.as_str().is_some_and(|text| options.contains(&text)),
            Self::StringOrNull => value.is_string() || value.is_null(),
            Self::StringList => value
                .as_array()
                .is_some_and(|items| items.iter().all(serde_json::Value::is_string)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Route {
    Plain,
    SideEffect,
}

/// `destructive` on a boolean key means "destructive when turned on".
#[derive(Debug, Clone, Copy)]
pub struct SettableKey {
    pub path: &'static str,
    pub kind: SettableKind,
    pub destructive: bool,
    pub route: Route,
    pub range: Option<(i64, i64)>,
    pub safe_values: &'static [&'static str],
}

const fn key(
    path: &'static str,
    kind: SettableKind,
    destructive: bool,
    route: Route,
) -> SettableKey {
    SettableKey {
        path,
        kind,
        destructive,
        route,
        range: None,
        safe_values: &[],
    }
}

const fn bounded(
    path: &'static str,
    kind: SettableKind,
    destructive: bool,
    range: (i64, i64),
) -> SettableKey {
    SettableKey {
        range: Some(range),
        ..key(path, kind, destructive, Route::Plain)
    }
}

const fn turning_off_is_safe(setting: SettableKey, safe: &'static [&'static str]) -> SettableKey {
    SettableKey {
        safe_values: safe,
        ..setting
    }
}

use Route::{Plain, SideEffect};
use SettableKind::{Bool, Enum, Int, IntOrNull, String, StringList, StringOrNull};

const CORNERS: &[&str] = &["top-left", "top-right", "bottom-left", "bottom-right"];

pub static SETTABLE: &[SettableKey] = &[
    key("preferred_editor", String, false, Plain),
    key("sidebar_dot_grid", Bool, false, Plain),
    key("panel_focus_pulse", Bool, false, Plain),
    key("panel_glow", Bool, false, Plain),
    key("toast_accent_border", Bool, false, Plain),
    key("pr_guide_auto", Bool, true, Plain),
    key("notice_corner", Enum(CORNERS), false, Plain),
    key("notice_corner_browser", Enum(CORNERS), false, Plain),
    key("default_agent", StringOrNull, false, Plain),
    key(
        "keyboard_ownership",
        Enum(&["nergal", "agent"]),
        false,
        Plain,
    ),
    key("linear_default_view", StringOrNull, false, Plain),
    key("linear_show_completed", Bool, false, Plain),
    key("linear_show_vault", Bool, false, Plain),
    key("reading_mode_terminal", Bool, false, Plain),
    key("reading_mode_markdown", Bool, false, Plain),
    key("reading_mode_full_width_tables", Bool, false, Plain),
    key("claude_keep_sessions_in_terminal", Bool, false, Plain),
    key("claude_binary", String, true, Plain),
    key("default_shell", String, true, Plain),
    key("hook_socket_path", String, true, Plain),
    key("transcripts_directory", String, true, Plain),
    key("summary.agent_command", StringOrNull, true, Plain),
    key("summary.api_base_url", StringOrNull, true, Plain),
    bounded(
        "agent_spawned_worktrees.soft_worktree_cap",
        Int,
        true,
        (0, 200),
    ),
    bounded("terminal_font_size", Int, false, (8, 32)),
    bounded("panel_text_scale", Int, false, (80, 160)),
    bounded("linear_poll_interval_secs", IntOrNull, false, (10, 86_400)),
    bounded("linear_active_window_days", IntOrNull, false, (0, 3_650)),
    key("linear_hidden_states", StringList, false, Plain),
    key("linear_collapsed_groups", StringList, false, Plain),
    turning_off_is_safe(
        key(
            "summary.backend",
            Enum(&["off", "agent_cli", "api_key"]),
            true,
            Plain,
        ),
        &["off"],
    ),
    key("summary.api_model", StringOrNull, false, Plain),
    key("summary.translation_language", StringOrNull, false, Plain),
    bounded("summary.history_window_days", Int, false, (0, 365)),
    bounded("cross_session.max_hops", Int, true, (1, 20)),
    bounded("cross_session.deadline_secs", Int, true, (60, 604_800)),
    bounded(
        "agent_spawned_worktrees.max_pending_per_session",
        Int,
        true,
        (1, 50),
    ),
    bounded(
        "agent_spawned_worktrees.request_timeout_secs",
        Int,
        true,
        (60, 86_400),
    ),
    key("mcp_server_enabled", Bool, true, SideEffect),
    key("cross_session.enabled", Bool, true, SideEffect),
    key("agent_spawned_worktrees.enabled", Bool, true, SideEffect),
    key(
        "notification_level",
        Enum(&["all", "waiting", "none"]),
        false,
        SideEffect,
    ),
    key("scratchpad_path", String, true, SideEffect),
];

pub static NOT_SETTABLE: &[(&str, &str)] = &[
    ("agent_control", "use agent-control.set"),
    ("theme_mode", "use theme.set"),
    (
        "custom_themes",
        "use theme.custom-create, theme.custom-update or theme.custom-delete",
    ),
    ("keymap_overrides", "use keymap.set"),
    ("agent_overrides", "use agent.override-set"),
    ("clickup_poll_interval_secs", "ClickUp is frozen"),
    ("clickup_default_view", "ClickUp is frozen"),
    (
        "summary.disabled_projects",
        "use summary.set-project-disabled",
    ),
];

pub const EXECUTING: [&str; 3] = ["claude_binary", "default_shell", "summary.agent_command"];

pub fn lookup(path: &str) -> Option<&'static SettableKey> {
    SETTABLE.iter().find(|key| key.path == path)
}

pub fn refusal_hint(path: &str) -> Option<&'static str> {
    NOT_SETTABLE
        .iter()
        .find(|(blocked, _)| {
            path == *blocked
                || path
                    .strip_prefix(blocked)
                    .is_some_and(|rest| rest.starts_with('.'))
        })
        .map(|(_, hint)| *hint)
}
