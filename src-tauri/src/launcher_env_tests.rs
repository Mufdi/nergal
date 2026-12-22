use super::clear;
use std::process::Command;

const CHILD_MARKER: &str = "NERGAL_LAUNCHER_ENV_TEST_CHILD";
const USER_SETTING: &str = "CLAUDE_CODE_USE_BEDROCK";
const AGENT_VIEW: &str = "CLAUDE_CODE_DISABLE_AGENT_VIEW";
const GIT_EDITOR: &str = "GIT_EDITOR";
const UNSET: &str = "<unset>";
const IDENTITY: [&str; 16] = [
    "CLAUDECODE",
    "CLAUDE_CODE_SESSION_ID",
    "CLAUDE_CODE_CHILD_SESSION",
    "CLAUDE_CODE_ENTRYPOINT",
    "CLAUDE_CODE_MESSAGING_SOCKET",
    "CLAUDE_CODE_MESSAGING_TOKEN",
    "CLAUDE_CODE_BRIDGE_SESSION_ID",
    "CLAUDE_PID",
    "AI_AGENT",
    "CLAUDE_EFFORT",
    "CLAUDE_CODE_EXECPATH",
    "CLAUDE_CODE_CHILD_NOTES_DIR",
    "CLAUDE_CODE_SESSION_ATTENDED",
    "CLAUDE_CODE_STARTER_READS_FOLDER_SETTINGS",
    "NERGAL_SESSION_ID",
    "NERGAL_AGENT_ID",
];

struct Report(String);

impl Report {
    fn value(&self, key: &str) -> &str {
        let prefix = format!("{key}=");
        self.0
            .lines()
            .find_map(|line| line.strip_prefix(prefix.as_str()))
            .unwrap_or_else(|| panic!("no {key} line in: {}", self.0))
    }
}

// The environment is process-wide, so `clear()` runs in a copy of the test binary. Returns `None`
// in that copy, where the calling test must stop.
fn clear_in_child(test_name: &str, vars: &[(&str, &str)]) -> Option<Report> {
    if std::env::var_os(CHILD_MARKER).is_some() {
        clear();
        let left: Vec<&str> = IDENTITY
            .into_iter()
            .filter(|key| std::env::var_os(key).is_some())
            .collect();
        println!("\nleft={}", left.join(","));
        for key in [USER_SETTING, AGENT_VIEW, GIT_EDITOR] {
            let value = std::env::var(key).unwrap_or_else(|_| UNSET.to_string());
            println!("{key}={value}");
        }
        return None;
    }

    let module = module_path!().split_once("::").unwrap().1;
    let test = format!("{module}::{test_name}");
    let mut child = Command::new(std::env::current_exe().unwrap());
    child
        .args(["--exact", &test, "--nocapture"])
        .env(CHILD_MARKER, "1");
    // The machine running the tests may export any of these.
    for key in ["NERGAL_SESSION_ID", "CLAUDECODE", GIT_EDITOR, AGENT_VIEW] {
        child.env_remove(key);
    }
    child.envs(vars.iter().copied());

    let output = child.output().unwrap();

    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    assert!(output.status.success(), "{stdout}");
    Some(Report(stdout))
}

#[test]
fn clear_drops_the_launcher_identity_and_keeps_user_settings() {
    let mut vars: Vec<(&str, &str)> = IDENTITY.into_iter().map(|key| (key, "outer")).collect();
    vars.push((USER_SETTING, "1"));
    let Some(report) = clear_in_child(
        "clear_drops_the_launcher_identity_and_keeps_user_settings",
        &vars,
    ) else {
        return;
    };

    assert_eq!(report.value("left"), "", "{}", report.0);
    assert_eq!(report.value(USER_SETTING), "1", "{}", report.0);
}

#[test]
fn clear_drops_the_agent_view_switch_set_by_a_nergal_session() {
    let Some(report) = clear_in_child(
        "clear_drops_the_agent_view_switch_set_by_a_nergal_session",
        &[("NERGAL_SESSION_ID", "outer"), (AGENT_VIEW, "1")],
    ) else {
        return;
    };

    assert_eq!(report.value(AGENT_VIEW), UNSET, "{}", report.0);
}

#[test]
fn clear_keeps_the_agent_view_switch_the_user_exported() {
    const NAME: &str = "clear_keeps_the_agent_view_switch_the_user_exported";
    let cases: [&[(&str, &str)]; 2] = [
        &[(AGENT_VIEW, "1")],
        &[("NERGAL_SESSION_ID", ""), (AGENT_VIEW, "1")],
    ];
    for vars in cases {
        let Some(report) = clear_in_child(NAME, vars) else {
            return;
        };

        assert_eq!(report.value(AGENT_VIEW), "1", "{vars:?}: {}", report.0);
    }
}

#[test]
fn clear_drops_the_git_editor_exported_by_claude_code() {
    let Some(report) = clear_in_child(
        "clear_drops_the_git_editor_exported_by_claude_code",
        &[("CLAUDECODE", "1"), (GIT_EDITOR, "true")],
    ) else {
        return;
    };

    assert_eq!(report.value(GIT_EDITOR), UNSET, "{}", report.0);
}

#[test]
fn clear_keeps_a_real_git_editor_inside_claude_code() {
    let Some(report) = clear_in_child(
        "clear_keeps_a_real_git_editor_inside_claude_code",
        &[("CLAUDECODE", "1"), (GIT_EDITOR, "vim")],
    ) else {
        return;
    };

    assert_eq!(report.value(GIT_EDITOR), "vim", "{}", report.0);
}

#[test]
fn clear_keeps_a_true_git_editor_outside_claude_code() {
    let Some(report) = clear_in_child(
        "clear_keeps_a_true_git_editor_outside_claude_code",
        &[(GIT_EDITOR, "true")],
    ) else {
        return;
    };

    assert_eq!(report.value(GIT_EDITOR), "true", "{}", report.0);
}

// `run()` needs a display, so the wiring is pinned on the source.
#[test]
fn run_clears_the_launcher_identity_before_the_path_probe() {
    let source = include_str!("lib.rs");
    let run = &source[source.find("pub fn run()").unwrap()..];
    let probe = run.find("augment_path_from_user_shell();").unwrap();

    assert!(run[..probe].contains("launcher_env::clear();"));
}
