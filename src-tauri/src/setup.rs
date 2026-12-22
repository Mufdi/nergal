use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde_json::{Map, Value, json};

/// Hook definitions for Claude Code integration.
const HOOKS: &[HookDef] = &[
    HookDef {
        event: "SessionStart",
        matcher: None,
        command: "nergal hook send session-start",
        is_async: true,
        timeout: None,
        if_condition: None,
    },
    HookDef {
        event: "SessionEnd",
        matcher: None,
        command: "nergal hook send session-end",
        is_async: true,
        timeout: None,
        if_condition: None,
    },
    HookDef {
        event: "PermissionRequest",
        matcher: Some("ExitPlanMode"),
        command: "nergal hook plan-review",
        is_async: false,
        timeout: Some(86400),
        if_condition: None,
    },
    HookDef {
        event: "PreToolUse",
        matcher: None,
        command: "nergal hook send pre-tool",
        is_async: true,
        timeout: None,
        if_condition: None,
    },
    HookDef {
        event: "PostToolUse",
        matcher: Some(
            "Write|Edit|MultiEdit|Bash|TaskCreate|TaskUpdate|TodoWrite|NotebookEdit|Create|AskUserQuestion|ExitPlanMode",
        ),
        command: "nergal hook send tool-done",
        is_async: true,
        timeout: None,
        if_condition: None,
    },
    HookDef {
        event: "PreToolUse",
        matcher: Some("AskUserQuestion"),
        command: "nergal hook ask-user",
        is_async: false,
        timeout: Some(86400),
        if_condition: None,
    },
    HookDef {
        event: "Notification",
        matcher: Some("permission_prompt|agent_needs_input|agent_completed"),
        command: "nergal hook notification",
        is_async: true,
        timeout: None,
        if_condition: None,
    },
    HookDef {
        event: "SubagentStart",
        matcher: Some(".+"),
        command: "nergal hook send subagent-start",
        is_async: true,
        timeout: None,
        if_condition: None,
    },
    HookDef {
        event: "SubagentStop",
        matcher: Some(".+"),
        command: "nergal hook send subagent-stop",
        is_async: true,
        timeout: None,
        if_condition: None,
    },
    HookDef {
        event: "Stop",
        matcher: None,
        command: "nergal hook send stop",
        is_async: true,
        timeout: None,
        if_condition: None,
    },
    // Cross-session notes clear when the turn that processed them ends; without this the
    // Claude Code turn counter never advances and a processed message is requeued on exit.
    HookDef {
        event: "UserPromptSubmit",
        matcher: None,
        command: "nergal hook send user-prompt",
        is_async: true,
        timeout: None,
        if_condition: None,
    },
    HookDef {
        event: "UserPromptSubmit",
        matcher: None,
        command: "nergal hook inject-edits",
        is_async: false,
        timeout: None,
        if_condition: None,
    },
];

struct HookDef {
    event: &'static str,
    matcher: Option<&'static str>,
    command: &'static str,
    is_async: bool,
    timeout: Option<u64>,
    if_condition: Option<&'static str>,
}

/// Hooks that should be removed during setup (superseded by new definitions).
const OBSOLETE_HOOKS: &[ObsoleteHook] = &[
    ObsoleteHook {
        event: "PreToolUse",
        command: "nergal hook send plan-ready",
        only_without_matcher: false,
    },
    // PostToolUse without matcher replaced by filtered version
    ObsoleteHook {
        event: "PostToolUse",
        command: "nergal hook send tool-done",
        only_without_matcher: true,
    },
    // CC never shipped these hook events; CC v2.1.138+ rejects the keys as invalid.
    ObsoleteHook {
        event: "CwdChanged",
        command: "nergal hook send cwd-changed",
        only_without_matcher: false,
    },
    ObsoleteHook {
        event: "FileChanged",
        command: "nergal hook send file-changed",
        only_without_matcher: false,
    },
    ObsoleteHook {
        event: "PermissionDenied",
        command: "nergal hook send permission-denied",
        only_without_matcher: false,
    },
    ObsoleteHook {
        event: "TaskCompleted",
        command: "nergal hook send task-done",
        only_without_matcher: false,
    },
    ObsoleteHook {
        event: "TaskCreated",
        command: "nergal hook send task-created",
        only_without_matcher: false,
    },
];

struct ObsoleteHook {
    event: &'static str,
    command: &'static str,
    /// Only remove if the entry has no `matcher` field.
    only_without_matcher: bool,
}

/// Command for CC's top-level `statusLine` key (not a hook). CC runs it on
/// every render and pipes its session snapshot to stdin; the native reader
/// forwards it to the GUI as an AgentStatus.
const STATUSLINE_COMMAND: &str = "nergal hook statusline";

#[derive(Debug)]
struct SetupChanges {
    removed: Vec<&'static str>,
    added: Vec<&'static str>,
    skipped: Vec<&'static str>,
    statusline_added: bool,
}

impl SetupChanges {
    fn is_empty(&self) -> bool {
        self.added.is_empty() && self.removed.is_empty() && !self.statusline_added
    }
}

#[derive(Debug, serde::Serialize)]
pub struct HooksStatus {
    pub registered: bool,
    pub settings_path: String,
    pub binary_on_path: bool,
}

fn apply_setup(settings: &mut Map<String, Value>) -> Result<SetupChanges> {
    let hooks_obj = settings
        .entry("hooks")
        .or_insert_with(|| Value::Object(Map::new()));

    let Value::Object(hooks_map) = hooks_obj else {
        anyhow::bail!("~/.claude/settings.json: 'hooks' is not an object");
    };

    // merge_hook skips non-array events silently; fail loudly so the user learns
    // which key leaves its hook dead. Only events Nergal manages are inspected:
    // an unrelated malformed key must not block setup.
    for event in HOOKS
        .iter()
        .map(|h| h.event)
        .chain(OBSOLETE_HOOKS.iter().map(|o| o.event))
    {
        if hooks_map.get(event).is_some_and(|v| !v.is_array()) {
            anyhow::bail!("~/.claude/settings.json: hooks.{event} is not an array");
        }
    }

    let mut removed = Vec::new();
    for obs in OBSOLETE_HOOKS {
        if remove_hook(hooks_map, obs) {
            removed.push(obs.command);
        }
    }

    let mut added = Vec::new();
    let mut skipped = Vec::new();

    let wrapper_prefix = detect_wrapper_prefix(hooks_map);

    for def in HOOKS {
        if merge_hook(hooks_map, def, wrapper_prefix.as_deref()) {
            added.push(def.event);
        } else {
            skipped.push(def.event);
        }
    }

    // `statusLine` is a top-level key, not under `hooks` — merge it after the
    // hooks_map borrow ends.
    let statusline_added = merge_statusline(settings);

    Ok(SetupChanges {
        removed,
        added,
        skipped,
        statusline_added,
    })
}

/// Run the setup command: configure Claude Code hooks in ~/.claude/settings.json.
pub fn run() -> Result<()> {
    run_at(&settings_path()?)
}

pub(crate) fn run_at(settings_path: &Path) -> Result<()> {
    let mut settings = load_settings(settings_path)?;
    let changes = apply_setup(&mut settings)?;

    if changes.is_empty() {
        println!("All nergal hooks already configured. Nothing to do.");
        return Ok(());
    }

    backup_settings(settings_path)?;
    save_settings(settings_path, &settings)?;

    println!("Configured nergal hooks in {}", settings_path.display());
    println!();
    for cmd in &changes.removed {
        println!("  - {cmd} (obsolete, removed)");
    }
    for event in &changes.added {
        println!("  + {event}");
    }
    if changes.statusline_added {
        println!("  + statusLine");
    }
    for event in &changes.skipped {
        println!("  ~ {event} (already present, kept existing)");
    }
    println!();
    println!("Backup saved as {}.bak", settings_path.display());

    Ok(())
}

pub fn hooks_status() -> Result<HooksStatus> {
    hooks_status_at(&settings_path()?)
}

/// An AppImage mount vanishes when the app exits, so a `nergal` resolved inside
/// `$APPDIR` would leave the registered hooks dead; one installed elsewhere works.
#[cfg(any(not(windows), test))]
fn binary_usable(resolved: Option<&Path>, appdir: Option<&Path>) -> bool {
    match (resolved, appdir) {
        (None, _) => false,
        (Some(_), None) => true,
        (Some(bin), Some(dir)) => !bin.starts_with(dir),
    }
}

#[cfg(not(windows))]
pub(crate) fn binary_on_path() -> bool {
    binary_usable(
        which::which("nergal").ok().as_deref(),
        std::env::var_os("APPDIR").map(PathBuf::from).as_deref(),
    )
}

#[cfg(windows)]
pub(crate) fn binary_on_path() -> bool {
    true
}

pub(crate) fn hooks_status_at(path: &Path) -> Result<HooksStatus> {
    let mut settings = match std::fs::read_to_string(path) {
        Ok(contents) => parse_settings(&contents)?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Map::new(),
        Err(e) => return Err(e).context("reading settings.json"),
    };
    let registered = apply_setup(&mut settings)?.is_empty();
    Ok(HooksStatus {
        registered,
        settings_path: path.to_string_lossy().into_owned(),
        binary_on_path: binary_on_path(),
    })
}

/// Match a configured hook command against a target `nergal hook …` command,
/// accepting both the bare binary form and the user-installed
/// `nergal-conditional.sh` wrapper form (see `docs/hooks.md`). Without this,
/// settings.json entries that route through the wrapper are invisible to
/// `nergal hook setup` cleanup and merge logic.
fn matches_hook_command(cmd: &str, target: &str) -> bool {
    if cmd == target {
        return true;
    }
    if let Some(args) = target.strip_prefix("nergal hook ")
        && cmd.contains(WRAPPER_MARKER)
    {
        return cmd.ends_with(args);
    }
    // Absolute-exe form (Windows): the bundled command pins the install path
    // (`"<…\nergal.exe>" hook send …`, see `platform_command`) because the
    // install dir is not on PATH. It no longer starts with `nergal ` but keeps
    // the same `hook …` tail — match on that so cleanup/idempotency recognize
    // their own entries. The `hook ` token (absent from the wrapper form) keeps
    // this from colliding with the wrapper branch above.
    if let Some(tail) = target.strip_prefix("nergal ")
        && cmd.contains("nergal")
        && cmd.ends_with(tail)
    {
        return true;
    }
    false
}

const WRAPPER_MARKER: &str = "/nergal-conditional.sh ";

/// Wrapper prefix (full script path + trailing space) of one configured
/// command, if it routes through `nergal-conditional.sh`.
fn wrapper_prefix_of(cmd: &str) -> Option<String> {
    let pos = cmd.find(WRAPPER_MARKER)?;
    Some(cmd[..pos + WRAPPER_MARKER.len()].to_string())
}

/// Scan every configured hook command for the `nergal-conditional.sh`
/// wrapper. Deterministic rule for new entries: any existing wrapper-form
/// nergal entry ⇒ install new entries wrapped (a bare entry on a wrapper
/// machine would spawn-and-fail on every prompt of every CC session outside
/// nergal); none ⇒ install bare.
fn detect_wrapper_prefix(hooks_map: &Map<String, Value>) -> Option<String> {
    for entries in hooks_map.values() {
        let Some(arr) = entries.as_array() else {
            continue;
        };
        for entry in arr {
            let Some(hooks) = entry.get("hooks").and_then(|h| h.as_array()) else {
                continue;
            };
            for h in hooks {
                if let Some(prefix) = h
                    .get("command")
                    .and_then(|c| c.as_str())
                    .and_then(wrapper_prefix_of)
                {
                    return Some(prefix);
                }
            }
        }
    }
    None
}

/// Format a hook command pinned to an absolute executable path:
/// `"<exe>" hook send …`. Quoted so an install path with spaces (Windows
/// `Program Files`) survives Claude Code's shell split. Pure string logic,
/// unit-tested directly.
#[cfg(any(windows, test))]
fn abs_exe_command(exe: &str, def_command: &str) -> String {
    match def_command.strip_prefix("nergal ") {
        Some(args) => format!("\"{exe}\" {args}"),
        None => def_command.to_string(),
    }
}

/// Platform-resolved command for a NEW hook entry. On Windows the bundled app
/// dir is not on PATH (the NSIS installer adds no PATH entry), so a bare
/// `nergal …` command can't be spawned — Claude Code fails to find the binary
/// and the hook silently no-ops (dead Activities/Tasks/plan-review/ask-user).
/// Pin the absolute current-exe path, mirroring the MCP shim
/// (`mcp::registration::shim_command`). Unix keeps the bare form: the
/// `.deb`/`.rpm` puts `nergal` on PATH and the conditional-wrapper + cleanup
/// matching key off the bare string.
fn platform_command(def_command: &str) -> String {
    #[cfg(windows)]
    {
        let exe = std::env::current_exe()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|_| "nergal".to_string());
        abs_exe_command(&exe, def_command)
    }
    #[cfg(not(windows))]
    {
        def_command.to_string()
    }
}

/// Synthesize the on-disk command for a new entry: wrapper form when the
/// settings already route nergal hooks through the wrapper, otherwise the
/// platform-resolved form (absolute exe on Windows, bare on Unix).
fn synthesize_command(def_command: &str, wrapper_prefix: Option<&str>) -> String {
    match (wrapper_prefix, def_command.strip_prefix("nergal hook ")) {
        (Some(prefix), Some(args)) => format!("{prefix}{args}"),
        _ => platform_command(def_command),
    }
}

/// Remove an obsolete hook entry. Returns true if removed.
fn remove_hook(hooks_map: &mut Map<String, Value>, obs: &ObsoleteHook) -> bool {
    let Some(Value::Array(arr)) = hooks_map.get_mut(obs.event) else {
        return false;
    };

    let before = arr.len();
    arr.retain(|entry| {
        if obs.only_without_matcher && entry.get("matcher").is_some() {
            return true;
        }
        let Some(hooks) = entry.get("hooks").and_then(|h| h.as_array()) else {
            return true;
        };
        !hooks.iter().any(|h| {
            h.get("command")
                .and_then(|c| c.as_str())
                .is_some_and(|c| matches_hook_command(c, obs.command))
        })
    });

    let removed = arr.len() < before;

    if arr.is_empty() {
        hooks_map.remove(obs.event);
    }

    removed
}

/// Merge a single hook into the hooks map. Returns true if the map was modified
/// (added new entry OR upgraded matcher of existing entry), false if already
/// correct. Matcher upgrade keeps the same command/wrapper choice intact —
/// only the matcher pattern changes. New entries synthesize the wrapper form
/// when `wrapper_prefix` is set (see [`detect_wrapper_prefix`]).
fn merge_hook(
    hooks_map: &mut Map<String, Value>,
    def: &HookDef,
    wrapper_prefix: Option<&str>,
) -> bool {
    let entries = hooks_map
        .entry(def.event)
        .or_insert_with(|| Value::Array(Vec::new()));

    let Value::Array(arr) = entries else {
        return false;
    };

    if let Some(idx) = arr.iter().position(|entry| {
        entry
            .get("hooks")
            .and_then(|h| h.as_array())
            .is_some_and(|hooks| {
                hooks.iter().any(|h| {
                    h.get("command")
                        .and_then(|c| c.as_str())
                        .is_some_and(|c| matches_hook_command(c, def.command))
                })
            })
    }) {
        let entry_matcher = arr[idx].get("matcher").and_then(|m| m.as_str());
        if entry_matcher == def.matcher {
            return false;
        }
        let Some(obj) = arr[idx].as_object_mut() else {
            return false;
        };
        match def.matcher {
            Some(m) => {
                obj.insert("matcher".into(), Value::String(m.into()));
            }
            None => {
                obj.remove("matcher");
            }
        }
        return true;
    }

    let mut hook = json!({
        "type": "command",
        "command": synthesize_command(def.command, wrapper_prefix),
    });
    if def.is_async {
        hook.as_object_mut()
            .expect("just created")
            .insert("async".into(), Value::Bool(true));
    }
    if let Some(timeout) = def.timeout {
        hook.as_object_mut()
            .expect("just created")
            .insert("timeout".into(), Value::Number(timeout.into()));
    }
    if let Some(condition) = def.if_condition {
        hook.as_object_mut()
            .expect("just created")
            .insert("if".into(), Value::String(condition.into()));
    }

    let mut entry = json!({
        "hooks": [hook],
    });
    if let Some(matcher) = def.matcher {
        entry
            .as_object_mut()
            .expect("just created")
            .insert("matcher".into(), Value::String(matcher.into()));
    }
    arr.push(entry);
    true
}

/// Install CC's top-level `statusLine` key so the status bar is fed by the
/// native `nergal hook statusline` reader instead of an external shell feeder
/// (the Linux setup used a hand-authored bash+jq script, absent on Windows).
///
/// Never clobbers an existing `statusLine`: a user who wired their own command
/// keeps it, and a re-run is a no-op. Returns true only when a fresh key was
/// inserted.
fn merge_statusline(settings: &mut Map<String, Value>) -> bool {
    if settings.contains_key("statusLine") {
        return false;
    }
    settings.insert(
        "statusLine".into(),
        json!({
            "type": "command",
            "command": platform_command(STATUSLINE_COMMAND),
        }),
    );
    true
}

pub(crate) fn settings_path() -> Result<PathBuf> {
    let home = dirs::home_dir().context("cannot determine home directory")?;
    Ok(home.join(".claude").join("settings.json"))
}

fn parse_settings(contents: &str) -> Result<Map<String, Value>> {
    let val: Value = serde_json::from_str(contents).context("invalid JSON in settings.json")?;
    let Value::Object(map) = val else {
        anyhow::bail!("settings.json root is not an object");
    };
    Ok(map)
}

fn load_settings(path: &Path) -> Result<Map<String, Value>> {
    match std::fs::read_to_string(path) {
        Ok(contents) => parse_settings(&contents),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            Ok(Map::new())
        }
        Err(e) => Err(e).context("reading settings.json"),
    }
}

fn backup_settings(path: &Path) -> Result<()> {
    if path.exists() {
        let backup = path.with_extension("json.bak");
        std::fs::copy(path, &backup).context("creating settings backup")?;
    }
    Ok(())
}

fn save_settings(path: &Path, settings: &Map<String, Value>) -> Result<()> {
    let json = serde_json::to_string_pretty(&Value::Object(settings.clone()))?;
    crate::atomic_write::write_atomic(path, json).context("writing settings.json")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matcher_accepts_bare_form() {
        assert!(matches_hook_command(
            "nergal hook send tool-done",
            "nergal hook send tool-done",
        ));
    }

    #[test]
    fn matcher_accepts_wrapper_form() {
        assert!(matches_hook_command(
            "/home/u/.claude/hooks/nergal-conditional.sh send tool-done",
            "nergal hook send tool-done",
        ));
    }

    #[test]
    fn matcher_rejects_unrelated_command() {
        assert!(!matches_hook_command(
            "echo send tool-done",
            "nergal hook send tool-done",
        ));
    }

    #[test]
    fn matcher_rejects_wrong_args_via_wrapper() {
        assert!(!matches_hook_command(
            "/home/u/.claude/hooks/nergal-conditional.sh send cwd-changed",
            "nergal hook send tool-done",
        ));
    }

    #[test]
    fn matcher_rejects_lookalike_script_name() {
        assert!(!matches_hook_command(
            "/usr/bin/not-nergal-conditional.sh send tool-done",
            "nergal hook send tool-done",
        ));
    }

    #[test]
    fn matcher_accepts_absolute_exe_form() {
        // Windows bundled form: install path pinned + quoted (dir not on PATH).
        assert!(matches_hook_command(
            "\"C:\\Program Files\\nergal\\nergal.exe\" hook send tool-done",
            "nergal hook send tool-done",
        ));
    }

    #[test]
    fn matcher_rejects_wrong_args_via_absolute_exe() {
        assert!(!matches_hook_command(
            "\"C:\\Program Files\\nergal\\nergal.exe\" hook send tool-done",
            "nergal hook send cwd-changed",
        ));
    }

    #[test]
    fn abs_exe_command_quotes_path_and_keeps_hook_tail() {
        assert_eq!(
            abs_exe_command(
                "C:\\Program Files\\nergal\\nergal.exe",
                "nergal hook send session-start"
            ),
            "\"C:\\Program Files\\nergal\\nergal.exe\" hook send session-start"
        );
    }

    #[test]
    fn remove_hook_clears_wrapper_entry_and_drops_empty_event() {
        let mut hooks_map = Map::new();
        hooks_map.insert(
            "CwdChanged".into(),
            json!([{
                "hooks": [{
                    "type": "command",
                    "command": "/home/u/.claude/hooks/nergal-conditional.sh send cwd-changed",
                    "async": true,
                }]
            }]),
        );

        let obs = ObsoleteHook {
            event: "CwdChanged",
            command: "nergal hook send cwd-changed",
            only_without_matcher: false,
        };

        assert!(remove_hook(&mut hooks_map, &obs));
        assert!(!hooks_map.contains_key("CwdChanged"));
    }

    #[test]
    fn merge_hook_upgrades_matcher_in_place_for_wrapper_entry() {
        let mut hooks_map = Map::new();
        hooks_map.insert(
            "PostToolUse".into(),
            json!([{
                "hooks": [{
                    "type": "command",
                    "command": "/home/u/.claude/hooks/nergal-conditional.sh send tool-done",
                    "async": true,
                }],
                "matcher": "Write|Edit"
            }]),
        );

        let def = HookDef {
            event: "PostToolUse",
            matcher: Some("Write|Edit|Bash|AskUserQuestion"),
            command: "nergal hook send tool-done",
            is_async: true,
            timeout: None,
            if_condition: None,
        };

        assert!(merge_hook(&mut hooks_map, &def, None));
        let arr = hooks_map["PostToolUse"].as_array().unwrap();
        assert_eq!(arr.len(), 1, "matcher upgrade must not duplicate");
        assert_eq!(
            arr[0].get("matcher").and_then(|m| m.as_str()),
            Some("Write|Edit|Bash|AskUserQuestion"),
            "matcher should be upgraded"
        );
        let cmd = arr[0]["hooks"][0]["command"].as_str().unwrap();
        assert!(
            cmd.contains("/nergal-conditional.sh "),
            "wrapper command must be preserved through matcher upgrade"
        );
    }

    fn hook_row(event: &str, command: &str) -> &'static HookDef {
        HOOKS
            .iter()
            .find(|h| h.event == event && h.command == command)
            .unwrap_or_else(|| panic!("no HOOKS row for {event} / {command}"))
    }

    #[test]
    fn notification_row_matches_permission_and_background_agent_types() {
        let row = hook_row("Notification", "nergal hook notification");
        assert_eq!(
            row.matcher,
            Some("permission_prompt|agent_needs_input|agent_completed")
        );
        assert!(row.is_async);
        assert_eq!(row.timeout, None);
    }

    #[test]
    fn subagent_start_row_is_async_with_wildcard_matcher() {
        let row = hook_row("SubagentStart", "nergal hook send subagent-start");
        assert_eq!(row.matcher, Some(".+"));
        assert!(row.is_async);
        assert_eq!(row.timeout, None);
    }

    #[test]
    fn subagent_stop_row_is_async_with_wildcard_matcher() {
        let row = hook_row("SubagentStop", "nergal hook send subagent-stop");
        assert_eq!(row.matcher, Some(".+"));
        assert!(row.is_async);
        assert_eq!(row.timeout, None);
    }

    #[test]
    fn merge_hook_upgrades_notification_matcher_in_place_for_wrapper_entry() {
        let mut hooks_map = Map::new();
        hooks_map.insert(
            "Notification".into(),
            json!([{
                "hooks": [{
                    "type": "command",
                    "command": "/home/u/.claude/hooks/nergal-conditional.sh notification",
                    "async": true,
                }],
                "matcher": "permission_prompt"
            }]),
        );

        let def = hook_row("Notification", "nergal hook notification");

        assert!(merge_hook(&mut hooks_map, def, None));
        let arr = hooks_map["Notification"].as_array().unwrap();
        assert_eq!(arr.len(), 1, "matcher upgrade must not duplicate");
        assert_eq!(
            arr[0].get("matcher").and_then(|m| m.as_str()),
            Some("permission_prompt|agent_needs_input|agent_completed")
        );
        let cmd = arr[0]["hooks"][0]["command"].as_str().unwrap();
        assert!(cmd.contains("/nergal-conditional.sh "));
    }

    #[test]
    fn merge_hook_upgrades_notification_matcher_in_place_for_bare_entry() {
        let mut hooks_map = Map::new();
        hooks_map.insert(
            "Notification".into(),
            json!([{
                "hooks": [{
                    "type": "command",
                    "command": "nergal hook notification",
                    "async": true,
                }],
                "matcher": "permission_prompt"
            }]),
        );

        let def = hook_row("Notification", "nergal hook notification");

        assert!(merge_hook(&mut hooks_map, def, None));
        let arr = hooks_map["Notification"].as_array().unwrap();
        assert_eq!(arr.len(), 1, "matcher upgrade must not duplicate");
        assert_eq!(
            arr[0].get("matcher").and_then(|m| m.as_str()),
            Some("permission_prompt|agent_needs_input|agent_completed")
        );
        assert_eq!(
            arr[0]["hooks"][0]["command"].as_str(),
            Some("nergal hook notification")
        );
    }

    #[test]
    fn merge_hook_treats_wrapper_form_as_present() {
        let mut hooks_map = Map::new();
        hooks_map.insert(
            "SessionStart".into(),
            json!([{
                "hooks": [{
                    "type": "command",
                    "command": "/home/u/.claude/hooks/nergal-conditional.sh send session-start",
                    "async": true,
                }]
            }]),
        );

        let def = HookDef {
            event: "SessionStart",
            matcher: None,
            command: "nergal hook send session-start",
            is_async: true,
            timeout: None,
            if_condition: None,
        };

        assert!(!merge_hook(&mut hooks_map, &def, None));
        let arr = hooks_map["SessionStart"].as_array().unwrap();
        assert_eq!(
            arr.len(),
            1,
            "should not duplicate when wrapper form already present"
        );
    }

    // Generic async fixture for merge/wrapper-synthesis tests; the command is
    // hypothetical on purpose — the logic under test is command-agnostic.
    const ASYNC_TEST_COMMAND: &str = "nergal hook send user-prompt";

    fn send_user_prompt_def() -> HookDef {
        HookDef {
            event: "UserPromptSubmit",
            matcher: None,
            command: ASYNC_TEST_COMMAND,
            is_async: true,
            timeout: None,
            if_condition: None,
        }
    }

    #[test]
    fn insertion_synthesizes_wrapper_form_when_existing_entries_are_wrapped() {
        let mut hooks_map = Map::new();
        hooks_map.insert(
            "Stop".into(),
            json!([{
                "hooks": [{
                    "type": "command",
                    "command": "/home/u/.claude/hooks/nergal-conditional.sh send stop",
                    "async": true,
                }]
            }]),
        );

        let prefix = detect_wrapper_prefix(&hooks_map);
        assert_eq!(
            prefix.as_deref(),
            Some("/home/u/.claude/hooks/nergal-conditional.sh ")
        );

        let def = send_user_prompt_def();
        assert!(merge_hook(&mut hooks_map, &def, prefix.as_deref()));
        let arr = hooks_map["UserPromptSubmit"].as_array().unwrap();
        assert_eq!(arr.len(), 1);
        assert_eq!(
            arr[0]["hooks"][0]["command"].as_str().unwrap(),
            "/home/u/.claude/hooks/nergal-conditional.sh send user-prompt",
        );
        assert_eq!(arr[0]["hooks"][0]["async"], Value::Bool(true));
    }

    #[test]
    fn insertion_synthesizes_wrapper_form_with_mixed_existing_forms() {
        // One bare + one wrapper entry: ANY wrapper entry wins (a bare entry
        // on a wrapper machine would spawn-and-fail outside nergal).
        let mut hooks_map = Map::new();
        hooks_map.insert(
            "SessionStart".into(),
            json!([{
                "hooks": [{
                    "type": "command",
                    "command": "nergal hook send session-start",
                    "async": true,
                }]
            }]),
        );
        hooks_map.insert(
            "Stop".into(),
            json!([{
                "hooks": [{
                    "type": "command",
                    "command": "/home/u/.claude/hooks/nergal-conditional.sh send stop",
                    "async": true,
                }]
            }]),
        );

        let prefix = detect_wrapper_prefix(&hooks_map);
        let def = send_user_prompt_def();
        assert!(merge_hook(&mut hooks_map, &def, prefix.as_deref()));
        assert_eq!(
            hooks_map["UserPromptSubmit"][0]["hooks"][0]["command"]
                .as_str()
                .unwrap(),
            "/home/u/.claude/hooks/nergal-conditional.sh send user-prompt",
        );
    }

    #[test]
    fn insertion_stays_bare_with_no_prior_entries() {
        let mut hooks_map = Map::new();
        let prefix = detect_wrapper_prefix(&hooks_map);
        assert!(prefix.is_none());

        let def = send_user_prompt_def();
        assert!(merge_hook(&mut hooks_map, &def, prefix.as_deref()));
        let cmd = hooks_map["UserPromptSubmit"][0]["hooks"][0]["command"]
            .as_str()
            .unwrap();
        #[cfg(unix)]
        assert_eq!(cmd, ASYNC_TEST_COMMAND);
        // 382f949: Windows pins the absolute exe path → `"<abs>\nergal.exe" hook send …`,
        // so the inserted command is the absolute form, not the bare `nergal hook send`.
        #[cfg(windows)]
        {
            assert!(cmd.ends_with("hook send user-prompt"), "got {cmd}");
            assert!(cmd.contains(".exe"), "got {cmd}");
        }
    }

    #[test]
    fn insertion_is_idempotent_across_reruns_in_both_forms() {
        // Wrapper machine: second run must find the wrapped entry and skip.
        let mut wrapped = Map::new();
        wrapped.insert(
            "Stop".into(),
            json!([{
                "hooks": [{
                    "type": "command",
                    "command": "/home/x/.claude/hooks/nergal-conditional.sh send stop",
                    "async": true,
                }]
            }]),
        );
        let def = send_user_prompt_def();
        let prefix = detect_wrapper_prefix(&wrapped);
        assert!(merge_hook(&mut wrapped, &def, prefix.as_deref()));
        let prefix = detect_wrapper_prefix(&wrapped);
        assert!(!merge_hook(&mut wrapped, &def, prefix.as_deref()));
        assert_eq!(wrapped["UserPromptSubmit"].as_array().unwrap().len(), 1);

        // Bare machine: same invariant.
        let mut bare = Map::new();
        assert!(merge_hook(&mut bare, &def, None));
        assert!(!merge_hook(&mut bare, &def, None));
        assert_eq!(bare["UserPromptSubmit"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn send_entry_coexists_with_inject_edits_under_same_event() {
        let mut hooks_map = Map::new();
        let inject = HookDef {
            event: "UserPromptSubmit",
            matcher: None,
            command: "nergal hook inject-edits",
            is_async: false,
            timeout: None,
            if_condition: None,
        };
        assert!(merge_hook(&mut hooks_map, &inject, None));
        assert!(merge_hook(&mut hooks_map, &send_user_prompt_def(), None));
        let arr = hooks_map["UserPromptSubmit"].as_array().unwrap();
        assert_eq!(arr.len(), 2, "second entry must push, not replace");
        // Re-run touches neither.
        assert!(!merge_hook(&mut hooks_map, &inject, None));
        assert!(!merge_hook(&mut hooks_map, &send_user_prompt_def(), None));
        assert_eq!(hooks_map["UserPromptSubmit"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn merge_statusline_inserts_when_absent() {
        let mut settings = Map::new();
        assert!(merge_statusline(&mut settings));
        let sl = &settings["statusLine"];
        assert_eq!(sl["type"], "command");
        let cmd = sl["command"].as_str().unwrap();
        // Unix keeps the bare form; Windows pins the absolute exe path (PATH
        // gap), so assert on the stable `hook statusline` tail across both.
        assert!(cmd.ends_with("hook statusline"), "got {cmd}");
        #[cfg(unix)]
        assert_eq!(cmd, STATUSLINE_COMMAND);
        #[cfg(windows)]
        assert!(cmd.contains(".exe"), "got {cmd}");
    }

    #[test]
    fn merge_statusline_never_clobbers_existing() {
        let mut settings = Map::new();
        settings.insert(
            "statusLine".into(),
            json!({ "type": "command", "command": "/home/me/.claude/my-statusline.sh" }),
        );
        assert!(!merge_statusline(&mut settings));
        assert_eq!(
            settings["statusLine"]["command"].as_str().unwrap(),
            "/home/me/.claude/my-statusline.sh",
            "a user's own statusLine must be preserved"
        );
    }

    #[test]
    fn merge_statusline_is_idempotent() {
        let mut settings = Map::new();
        assert!(merge_statusline(&mut settings));
        assert!(!merge_statusline(&mut settings));
    }
}

#[cfg(test)]
#[path = "setup_status_tests.rs"]
mod status_tests;
