use serde_json::{Map, Value};

const MAX_STRING: usize = 80;
pub(crate) const MAX_SUMMARY: usize = 400;
const MAX_COMMAND: usize = 64;
const MAX_SHELL_COMMAND: usize = 40;
const MAX_LABEL: usize = 80;
const SECRET_SEGMENTS: [&str; 4] = ["key", "token", "secret", "password"];

pub(crate) fn looks_secret(name: &str) -> bool {
    name.split(['_', '.', '-'])
        .any(|segment| SECRET_SEGMENTS.contains(&segment.to_ascii_lowercase().as_str()))
}

pub(crate) fn cut(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let kept: String = text.chars().take(max).collect();
    format!("{kept}…")
}

fn scrub(value: &Value) -> Value {
    match value {
        Value::String(text) => Value::String(cut(text, MAX_STRING)),
        Value::Array(items) => Value::Array(items.iter().map(scrub).collect()),
        Value::Object(map) => Value::Object(scrub_map(map, false, false)),
        other => other.clone(),
    }
}

/// The label identifies a shell; its command is code, so the log keeps only the start of it.
fn scrub_shells(shells: &[Value]) -> Value {
    Value::Array(
        shells
            .iter()
            .map(|shell| match shell {
                Value::Object(map) => Value::Object(
                    map.iter()
                        .map(|(key, value)| match (key.as_str(), value) {
                            ("command", Value::String(text)) => {
                                (key.clone(), Value::String(cut(text, MAX_SHELL_COMMAND)))
                            }
                            _ => (key.clone(), scrub(value)),
                        })
                        .collect(),
                ),
                other => scrub(other),
            })
            .collect(),
    )
}

fn scrub_map(map: &Map<String, Value>, keep_key: bool, hides_content: bool) -> Map<String, Value> {
    map.iter()
        .map(|(name, value)| {
            let masked = looks_secret(name) && !(keep_key && name == "key");
            let value = match (name.as_str(), value) {
                _ if masked => Value::String("***".into()),
                ("content" | "merged", Value::String(text)) if hides_content => {
                    Value::String(format!("***({} bytes)", text.len()))
                }
                ("env_shells" | "suggestions", Value::Array(shells)) => scrub_shells(shells),
                ("ordered_ids", Value::Array(ids)) => Value::String(format!("{} ids", ids.len())),
                _ => scrub(value),
            };
            (name.clone(), value)
        })
        .collect()
}

pub fn args_summary(command: &str, args: &Value) -> String {
    let names_a_setting = matches!(command, "settings.get" | "settings.set");
    let scrubbed = match args {
        Value::Object(map) => {
            let hides_content = matches!(
                command,
                "file.write" | "openspec.write" | "plan.save" | "conflict.resolve"
            );
            let mut out = scrub_map(map, names_a_setting, hides_content);
            let secret_setting = command == "settings.set"
                && map
                    .get("key")
                    .and_then(Value::as_str)
                    .is_some_and(looks_secret);
            if secret_setting && out.contains_key("value") {
                out.insert("value".into(), Value::String("***".into()));
            }
            Value::Object(out)
        }
        other => scrub(other),
    };
    let text = scrubbed.to_string();
    if text.chars().count() <= MAX_SUMMARY {
        return text;
    }
    let kept: String = text.chars().take(MAX_SUMMARY - 1).collect();
    format!("{kept}…")
}

/// What a call did that its arguments cannot say: the key of `linear.add-workspace` names no
/// organization until Linear answers.
pub fn result_note(command: &str, result: &Value) -> Option<String> {
    if command != "linear.add-workspace" {
        return None;
    }
    let field = |key: &str| result.get(key).and_then(Value::as_str).map(bounded_label);
    Some(format!(
        "added workspace {} ({})",
        field("name")?,
        field("org_id")?
    ))
}

/// A command name that is not a registry entry is attacker-chosen text.
pub fn bounded_command(name: &str) -> String {
    name.chars()
        .flat_map(|c| {
            if c.is_control() {
                c.escape_default().collect::<Vec<_>>()
            } else {
                vec![c]
            }
        })
        .take(MAX_COMMAND)
        .collect()
}

/// Unicode `Cf` plus the Default_Ignorable_Code_Point set: characters that render as nothing
/// (tags, joiners, variation selectors, fillers) and so can carry text the user cannot see.
pub(crate) fn is_unsafe_char(c: char) -> bool {
    c.is_control()
        || matches!(
            c,
            '\u{00AD}'
                | '\u{034F}'
                | '\u{0600}'..='\u{0605}'
                | '\u{061C}'
                | '\u{06DD}'
                | '\u{070F}'
                | '\u{0890}'..='\u{0891}'
                | '\u{08E2}'
                | '\u{115F}'..='\u{1160}'
                | '\u{17B4}'..='\u{17B5}'
                | '\u{180B}'..='\u{180F}'
                | '\u{200B}'..='\u{200F}'
                | '\u{202A}'..='\u{202E}'
                | '\u{2060}'..='\u{206F}'
                | '\u{3164}'
                | '\u{FE00}'..='\u{FE0F}'
                | '\u{FEFF}'
                | '\u{FFA0}'
                | '\u{FFF0}'..='\u{FFFB}'
                | '\u{110BD}'
                | '\u{110CD}'
                | '\u{13430}'..='\u{1343F}'
                | '\u{1BCA0}'..='\u{1BCA3}'
                | '\u{1D173}'..='\u{1D17A}'
                | '\u{E0000}'..='\u{E0FFF}'
        )
}

/// A session label is the name its own agent chose; control and bidi characters would let
/// it disguise itself in the log and the dialog.
pub fn bounded_label(label: &str) -> String {
    label
        .chars()
        .filter(|c| !is_unsafe_char(*c))
        .take(MAX_LABEL)
        .collect()
}

pub(crate) fn visible(text: &str) -> String {
    text.chars()
        .flat_map(|c| {
            if is_unsafe_char(c) {
                format!("\\u{{{:x}}}", c as u32).chars().collect::<Vec<_>>()
            } else {
                vec![c]
            }
        })
        .collect()
}

const CONFIRM_FREE_TEXT: usize = 200;
const CONFIRM_ESCALATION_TEXT: usize = 500;
const CONFIRM_BODY: usize = 1500;
const ESCALATION_KEYS: [&str; 9] = [
    "enabled",
    "free_mode",
    "key",
    "value",
    "launch_options",
    "permission_preset",
    "allow_skip_in_cycle",
    "startup_command",
    "agent",
];

fn ordered(map: &Map<String, Value>) -> Vec<(&String, &Value)> {
    let lead = ESCALATION_KEYS
        .iter()
        .filter_map(|name| map.get_key_value(*name));
    let rest = map
        .iter()
        .filter(|(name, _)| !ESCALATION_KEYS.contains(&name.as_str()));
    lead.chain(rest).collect()
}

/// Longest value of a field that runs as code; a longer one is refused rather than cut, since
/// the part the user cannot see is the part that executes.
pub const EXECUTING_TEXT_MAX: usize = 300;

/// Everything outside printable ASCII is spelled out, runs of spaces included, so two commands
/// that look alike in the dialog cannot be different.
pub fn strict(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    for (index, c) in chars.iter().enumerate() {
        let spaced = *c == ' '
            && (index == 0
                || index + 1 == chars.len()
                || chars[index - 1] == ' '
                || chars[index + 1] == ' ');
        match c {
            _ if spaced => out.push_str("\\x20"),
            '\\' => out.push_str("\\\\"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            ' '..='~' => out.push(*c),
            _ => out.push_str(&format!("\\u{{{:x}}}", *c as u32)),
        }
    }
    out
}

fn executing_setting(map: &Map<String, Value>) -> bool {
    map.get("key")
        .and_then(Value::as_str)
        .is_some_and(|key| super::commands::settable::EXECUTING.contains(&key))
}

pub fn oversized_executing_field(command: &str, args: &Value) -> Option<String> {
    fn walk(value: &Value, found: &mut Option<String>) {
        match value {
            Value::Object(map) => {
                for (key, inner) in map {
                    if key == "startup_command"
                        && inner
                            .as_str()
                            .is_some_and(|text| text.chars().count() > EXECUTING_TEXT_MAX)
                    {
                        found.get_or_insert_with(|| key.clone());
                    }
                    walk(inner, found);
                }
            }
            Value::Array(items) => {
                for item in items {
                    if item
                        .get("command")
                        .and_then(Value::as_str)
                        .is_some_and(|text| text.chars().count() > EXECUTING_TEXT_MAX)
                    {
                        found.get_or_insert_with(|| "command".to_string());
                    }
                    walk(item, found);
                }
            }
            _ => {}
        }
    }
    let mut found = None;
    walk(args, &mut found);
    if found.is_none()
        && command == "settings.set"
        && let Value::Object(map) = args
        && executing_setting(map)
        && map
            .get("value")
            .and_then(Value::as_str)
            .is_some_and(|text| text.chars().count() > EXECUTING_TEXT_MAX)
    {
        found = map.get("key").and_then(Value::as_str).map(str::to_string);
    }
    found
}

fn render(name: &str, value: &Value, executing: bool) -> String {
    match value {
        Value::String(text) if executing || name == "startup_command" || name == "command" => {
            format!("\"{}\"", strict(text))
        }
        Value::String(text) => {
            let limit = if ESCALATION_KEYS.contains(&name) {
                CONFIRM_ESCALATION_TEXT
            } else {
                CONFIRM_FREE_TEXT
            };
            format!("\"{}\"", cut(&visible(text), limit))
        }
        Value::Object(map) => {
            let runs = executing_setting(map);
            let pairs: Vec<String> = ordered(map)
                .into_iter()
                .map(|(key, inner)| {
                    format!(
                        "{}: {}",
                        visible(key),
                        render(key, inner, runs && key == "value")
                    )
                })
                .collect();
            format!("{{{}}}", pairs.join(", "))
        }
        Value::Array(items) => {
            let rendered: Vec<String> = items
                .iter()
                .map(|item| render(name, item, executing))
                .collect();
            format!("[{}]", rendered.join(", "))
        }
        other => other.to_string(),
    }
}

/// Dangerous fields lead and free text is cut, so a long prompt cannot push them out of view.
pub fn confirm_args(args: &Value) -> String {
    let text = match args {
        Value::Object(map) => {
            let runs = executing_setting(map);
            ordered(map)
                .into_iter()
                .map(|(key, value)| {
                    format!(
                        "{}: {}",
                        visible(key),
                        render(key, value, runs && key == "value")
                    )
                })
                .collect::<Vec<_>>()
                .join("\n")
        }
        other => render("", other, false),
    };
    if text.contains("startup_command: ") || executing_in(args) {
        return cut(&text, CONFIRM_BODY + EXECUTING_TEXT_MAX * 8);
    }
    cut(&text, CONFIRM_BODY)
}

fn executing_in(args: &Value) -> bool {
    matches!(args, Value::Object(map) if executing_setting(map))
}

const WHOLE_TEXT_ARGUMENTS: [(&str, &str); 4] = [
    ("linear.comment", "text"),
    ("linear.close-out", "comment"),
    ("linear.vault-write", "body"),
    ("scratchpad.write", "content"),
];

const MASK: &str = "***";

fn mask_dialog_value(command: &str, value: &Value) -> Value {
    match value {
        Value::Object(inner) => Value::Object(mask_dialog_map(command, inner, false)),
        Value::Array(items) => Value::Array(
            items
                .iter()
                .map(|item| mask_dialog_value(command, item))
                .collect(),
        ),
        other => other.clone(),
    }
}

fn mask_dialog_map(command: &str, map: &Map<String, Value>, top: bool) -> Map<String, Value> {
    let names_a_setting = top && matches!(command, "settings.get" | "settings.set");
    let secret_setting = top
        && command == "settings.set"
        && map
            .get("key")
            .and_then(Value::as_str)
            .is_some_and(looks_secret);
    map.iter()
        .map(|(name, value)| {
            let masked = looks_secret(name) && !(names_a_setting && name == "key");
            let whole_text = top && WHOLE_TEXT_ARGUMENTS.contains(&(command, name.as_str()));
            let shown = match value {
                _ if masked || (secret_setting && name == "value") => Value::String(MASK.into()),
                Value::String(text) if whole_text => Value::String(format!(
                    "({} characters, shown in full in the details above)",
                    text.chars().count()
                )),
                other => mask_dialog_value(command, other),
            };
            (name.clone(), shown)
        })
        .collect()
}

pub fn mask_for_dialog(command: &str, args: &Value) -> Value {
    match args {
        Value::Object(map) => Value::Object(mask_dialog_map(command, map, true)),
        other => other.clone(),
    }
}

pub fn confirm_args_for(command: &str, args: &Value) -> String {
    confirm_args(&mask_for_dialog(command, args))
}

/// Config maps whose keys are user data (project paths, action ids), not field names: a
/// project folder called `api-key-service` is not a secret.
const USER_KEYED_MAPS: [&str; 2] = ["agent_overrides", "keymap_overrides"];

fn mask_user_keyed(value: &Value) -> Value {
    match value {
        Value::Object(map) => Value::Object(
            map.iter()
                .map(|(key, inner)| (key.clone(), mask_secret_leaves(inner)))
                .collect(),
        ),
        other => mask_secret_leaves(other),
    }
}

pub fn mask_secret_leaves(tree: &Value) -> Value {
    match tree {
        Value::Object(map) => Value::Object(
            map.iter()
                .map(|(name, value)| {
                    let shown = match value {
                        Value::Null => Value::Null,
                        _ if USER_KEYED_MAPS.contains(&name.as_str()) => mask_user_keyed(value),
                        _ if looks_secret(name) && !value.is_object() => Value::String(MASK.into()),
                        other => mask_secret_leaves(other),
                    };
                    (name.clone(), shown)
                })
                .collect(),
        ),
        Value::Array(items) => Value::Array(items.iter().map(mask_secret_leaves).collect()),
        other => other.clone(),
    }
}

/// Line breaks and tabs stay real so a multi-line text reads as written; every other control,
/// bidi and zero-width character is spelled out like in `visible`.
pub fn visible_multiline(text: &str) -> String {
    text.chars()
        .flat_map(|c| {
            if matches!(c, '\n' | '\t') || !is_unsafe_char(c) {
                vec![c]
            } else {
                format!("\\u{{{:x}}}", c as u32).chars().collect::<Vec<_>>()
            }
        })
        .collect()
}

const AUTH_SCHEMES: &str = r"(?:(?:bearer|basic|token|digest|negotiate|ntlm)\s+)?";
const SECRET_NAME: &str = r"\b(?:[\w.-]*[_.-])?(?:api|access|private|client|secret|auth|refresh|session|app)?(?:key|token|secret|password|passwd)(?:[_.-][\w.-]*)?";
const NAME_END: &str = r#"\\?["']?\s*[:=]\s*"#;

type Shapes = Vec<(regex::Regex, &'static str)>;

static SECRET_SHAPES: std::sync::LazyLock<Shapes> =
    std::sync::LazyLock::new(|| secret_shapes(r"\b"));

/// The same shapes with ASCII word boundaries. A Unicode boundary makes the engine leave its fast
/// path on any accented text, which is too slow for the transcript search; the ASCII one holds at
/// every place the Unicode one does before these names, and at more.
static SPAN_SHAPES: std::sync::LazyLock<Shapes> =
    std::sync::LazyLock::new(|| secret_shapes(r"(?-u:\b)"));

fn secret_shapes(boundary: &str) -> Shapes {
    let name = format!("(?i)({SECRET_NAME}{NAME_END}");
    let auth = format!(r#"(?i)(\bauthorization{NAME_END}"#);
    let patterns: [(String, &str); 9] = [
        (format!(r#"{auth}\\?"{AUTH_SCHEMES})[^"\\]+"#), "${1}***"),
        (format!(r#"{auth}'{AUTH_SCHEMES})[^']+"#), "${1}***"),
        (format!(r#"{auth}{AUTH_SCHEMES})[^\s"',}}\\]+"#), "${1}***"),
        (format!(r#"{name}\\")[^"\\]+"#), "${1}***"),
        (format!(r#"{name}")(?:[^"\\]|\\.)+"#), "${1}***"),
        (format!(r#"{name}')[^']+"#), "${1}***"),
        (
            format!(r#"{name})(?:[^\s"',}}&\\]|\\[^\s"',}}&])+"#),
            "${1}***",
        ),
        (r#"(?i)(\bbearer\s+)[^\s"',}\\]+"#.to_string(), "${1}***"),
        (
            r"\b(?:lin_api_|lin_oauth_|sk-|ghp_|gho_|ghs_|github_pat_|xox[abpr]-)[A-Za-z0-9_-]+"
                .to_string(),
            MASK,
        ),
    ];
    patterns
        .iter()
        .filter_map(|(pattern, replacement)| {
            let pattern = pattern.replace(r"\b", boundary);
            regex::Regex::new(&pattern)
                .ok()
                .map(|re| (re, *replacement))
        })
        .collect()
}

/// Where each shared shape finds a value: after the first group, or at the whole match.
pub(crate) fn shape_value_spans(text: &str) -> Vec<std::ops::Range<usize>> {
    SPAN_SHAPES
        .iter()
        .flat_map(|(shape, _)| shape.captures_iter(text))
        .filter_map(|found| {
            let all = found.get(0)?;
            let start = found.get(1).map_or(all.start(), |name| name.end());
            Some(start..all.end())
        })
        .collect()
}

fn tilde_home(text: &str, home: &std::path::Path) -> String {
    let home = home.to_string_lossy();
    let home = home.trim_end_matches('/');
    if home.is_empty() {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(home) {
        let after = &rest[at + home.len()..];
        let continues = after
            .chars()
            .next()
            .is_some_and(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '.'));
        out.push_str(&rest[..at]);
        out.push_str(if continues { home } else { "~" });
        rest = after;
    }
    out.push_str(rest);
    out
}

/// A log or diagnostics text leaves the machine, so the home directory becomes `~` and every
/// credential shape is replaced before the text is shown.
pub fn mask_text(text: &str, home: &std::path::Path) -> String {
    let masked = SECRET_SHAPES
        .iter()
        .fold(text.to_string(), |acc, (shape, replacement)| {
            shape.replace_all(&acc, *replacement).into_owned()
        });
    tilde_home(&masked, home)
}

#[cfg(test)]
#[path = "redact_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "redact_confirm_tests.rs"]
mod confirm_tests;

#[cfg(test)]
#[path = "redact_strict_tests.rs"]
mod strict_tests;

#[cfg(test)]
#[path = "redact_sessions_tests.rs"]
mod sessions_tests;

#[cfg(test)]
#[path = "redact_review_tests.rs"]
mod review_tests;

#[cfg(test)]
#[path = "redact_integrations_tests.rs"]
mod integrations_tests;

#[cfg(test)]
#[path = "redact_round1_tests.rs"]
mod round1_tests;
