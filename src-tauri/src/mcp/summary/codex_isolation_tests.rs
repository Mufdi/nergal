// Contract (task 7.8): a Codex session summary reads untrusted transcript text, so beyond the
// read-only sandbox it ignores the user's config, keeps no session file, and runs with `--cd` on
// the same fresh empty directory the child's cwd is.
use super::agent_cli::spawn_plan;
use crate::agents::{HeadlessOutput, HeadlessPrintCommand};

const PROMPT: &str = "instruction\n\n---\nTRANSCRIPT:\nbody";

fn codex() -> HeadlessPrintCommand {
    HeadlessPrintCommand {
        binary: "codex".into(),
        args: vec!["exec".into()],
        output: HeadlessOutput::LastMessageFile {
            flag: "--output-last-message".into(),
        },
    }
}

fn claude() -> HeadlessPrintCommand {
    HeadlessPrintCommand {
        binary: "claude".into(),
        args: vec!["-p".into()],
        output: HeadlessOutput::Stdout,
    }
}

fn after(args: &[String], flag: &str) -> Option<String> {
    let at = args.iter().position(|a| a == flag)?;
    args.get(at + 1).cloned()
}

fn plan() -> super::agent_cli::SpawnPlan {
    spawn_plan(&codex(), PROMPT, Some(std::path::Path::new("answer.txt"))).unwrap()
}

#[test]
fn codex_ignores_the_users_config() {
    assert!(plan().args.contains(&"--ignore-user-config".to_string()));
}

#[test]
fn codex_keeps_no_session_file() {
    assert!(plan().args.contains(&"--ephemeral".to_string()));
}

#[test]
fn codex_is_rooted_on_the_empty_temp_dir_it_runs_in() {
    let plan = plan();

    assert_eq!(
        after(&plan.args, "--cd"),
        Some(plan.cwd.to_string_lossy().into_owned()),
        "args: {:?}",
        plan.args
    );
    assert!(plan.cwd.is_dir());
}

#[test]
fn codex_keeps_the_read_only_sandbox_the_answer_file_and_the_prompt_last() {
    let plan = plan();

    assert_eq!(after(&plan.args, "--sandbox"), Some("read-only".into()));
    assert!(plan.args.contains(&"--skip-git-repo-check".to_string()));
    assert_eq!(
        after(&plan.args, "--output-last-message"),
        Some("answer.txt".into())
    );
    assert_eq!(plan.args.first().map(String::as_str), Some("exec"));
    assert_eq!(plan.args.last().map(String::as_str), Some(PROMPT));
}

#[test]
fn claude_gets_none_of_the_codex_flags() {
    let plan = spawn_plan(&claude(), PROMPT, None).unwrap();

    for flag in ["--ignore-user-config", "--ephemeral", "--cd", "--sandbox"] {
        assert!(!plan.args.contains(&flag.to_string()), "{flag}");
    }
}
