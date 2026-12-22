use super::clear;
use std::process::Command;

const CHILD_MARKER: &str = "NERGAL_LAUNCHER_ENV_TEST_CHILD";
const USER_SETTING: &str = "CLAUDE_CODE_USE_BEDROCK";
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

// The environment is process-wide, so `clear()` runs in a copy of the test binary.
#[test]
fn clear_drops_the_launcher_identity_and_keeps_user_settings() {
    if std::env::var_os(CHILD_MARKER).is_some() {
        clear();
        let left: Vec<&str> = IDENTITY
            .into_iter()
            .filter(|key| std::env::var_os(key).is_some())
            .collect();
        println!("\nleft={}", left.join(","));
        println!("kept={}", std::env::var(USER_SETTING).unwrap_or_default());
        return;
    }

    let module = module_path!().split_once("::").unwrap().1;
    let test = format!("{module}::clear_drops_the_launcher_identity_and_keeps_user_settings");
    let mut child = Command::new(std::env::current_exe().unwrap());
    child
        .args(["--exact", &test, "--nocapture"])
        .env(CHILD_MARKER, "1")
        .env(USER_SETTING, "1");
    for key in IDENTITY {
        child.env(key, "outer");
    }

    let output = child.output().unwrap();

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{stdout}");
    let report = |prefix: &str| stdout.lines().find_map(|line| line.strip_prefix(prefix));
    assert_eq!(report("left="), Some(""), "{stdout}");
    assert_eq!(report("kept="), Some("1"), "{stdout}");
}

// `run()` needs a display, so the wiring is pinned on the source.
#[test]
fn run_clears_the_launcher_identity_before_the_path_probe() {
    let source = include_str!("lib.rs");
    let run = &source[source.find("pub fn run()").unwrap()..];
    let probe = run.find("augment_path_from_user_shell();").unwrap();

    assert!(run[..probe].contains("launcher_env::clear();"));
}
