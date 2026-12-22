use super::{apply_claude_images_env, apply_pty_env};
use crate::terminal::kitty_gate::KittySwitches;
use portable_pty::CommandBuilder;
use std::ffi::OsStr;

const IMAGES: &str = "CLAUDE_CODE_FORCE_TERMINAL_IMAGES";
const SESSION: &str = "NERGAL_SESSION_ID";

fn switches(disabled: bool, answer_queries: bool) -> KittySwitches {
    KittySwitches {
        disabled,
        answer_queries,
    }
}

fn on() -> KittySwitches {
    switches(false, true)
}

fn off_combinations() -> [(&'static str, KittySwitches); 3] {
    [
        ("disabled", switches(true, true)),
        ("answer off", switches(false, false)),
        ("both off", switches(true, false)),
    ]
}

fn clean_builder() -> CommandBuilder {
    let mut cmd = CommandBuilder::new("sh");
    cmd.env_remove(IMAGES);
    cmd.env_remove(SESSION);
    cmd.env_remove("TERM");
    cmd.env_remove("COLORTERM");
    cmd
}

#[test]
fn apply_claude_images_env_overrides_an_empty_value() {
    let mut cmd = clean_builder();
    cmd.env(IMAGES, "");
    apply_claude_images_env(&mut cmd, on());
    assert_eq!(cmd.get_env(IMAGES), Some(OsStr::new("1")));
}

#[test]
fn apply_claude_images_env_overrides_a_zero_value() {
    let mut cmd = clean_builder();
    cmd.env(IMAGES, "0");
    apply_claude_images_env(&mut cmd, on());
    assert_eq!(cmd.get_env(IMAGES), Some(OsStr::new("1")));
}

#[test]
fn apply_pty_env_with_a_session_forces_images_when_on() {
    let mut cmd = clean_builder();
    apply_pty_env(&mut cmd, on(), Some("s1"));
    assert_eq!(cmd.get_env(IMAGES), Some(OsStr::new("1")));
}

#[test]
fn apply_pty_env_without_a_session_forces_images_when_on() {
    let mut cmd = clean_builder();
    apply_pty_env(&mut cmd, on(), None);
    assert_eq!(cmd.get_env(IMAGES), Some(OsStr::new("1")));
}

#[test]
fn apply_pty_env_with_a_session_leaves_images_absent_for_every_off_combination() {
    for (name, s) in off_combinations() {
        let mut cmd = clean_builder();
        apply_pty_env(&mut cmd, s, Some("s1"));
        assert_eq!(cmd.get_env(IMAGES), None, "{name}");
    }
}

#[test]
fn apply_pty_env_without_a_session_leaves_images_absent_for_every_off_combination() {
    for (name, s) in off_combinations() {
        let mut cmd = clean_builder();
        apply_pty_env(&mut cmd, s, None);
        assert_eq!(cmd.get_env(IMAGES), None, "{name}");
    }
}

#[test]
fn apply_pty_env_removes_a_held_images_value_when_off() {
    let mut cmd = clean_builder();
    cmd.env(IMAGES, "1");
    apply_pty_env(&mut cmd, switches(true, true), None);
    assert_eq!(cmd.get_env(IMAGES), None);
}

#[test]
fn environment_of_a_new_session() {
    let mut cmd = clean_builder();
    cmd.env_remove("TERM_PROGRAM");
    apply_pty_env(&mut cmd, on(), Some("s1"));
    assert_eq!(cmd.get_env("TERM"), Some(OsStr::new("xterm-256color")));
    assert_eq!(cmd.get_env("COLORTERM"), Some(OsStr::new("truecolor")));
    assert_eq!(cmd.get_env(SESSION), Some(OsStr::new("s1")));
    assert_eq!(cmd.get_env("TERM_PROGRAM"), None);
}

#[test]
fn apply_pty_env_with_a_session_sets_term_and_colorterm() {
    let mut cmd = clean_builder();
    apply_pty_env(&mut cmd, on(), Some("s1"));
    assert_eq!(cmd.get_env("TERM"), Some(OsStr::new("xterm-256color")));
    assert_eq!(cmd.get_env("COLORTERM"), Some(OsStr::new("truecolor")));
}

#[test]
fn apply_pty_env_without_a_session_sets_term_and_colorterm() {
    let mut cmd = clean_builder();
    apply_pty_env(&mut cmd, on(), None);
    assert_eq!(cmd.get_env("TERM"), Some(OsStr::new("xterm-256color")));
    assert_eq!(cmd.get_env("COLORTERM"), Some(OsStr::new("truecolor")));
}

#[test]
fn apply_pty_env_sets_term_and_colorterm_when_images_are_off() {
    let mut cmd = clean_builder();
    apply_pty_env(&mut cmd, switches(true, false), None);
    assert_eq!(cmd.get_env("TERM"), Some(OsStr::new("xterm-256color")));
    assert_eq!(cmd.get_env("COLORTERM"), Some(OsStr::new("truecolor")));
}

#[test]
fn apply_pty_env_sets_the_session_id_only_for_some() {
    let mut cmd = clean_builder();
    apply_pty_env(&mut cmd, on(), Some("s1"));
    assert_eq!(cmd.get_env(SESSION), Some(OsStr::new("s1")));
}

#[test]
fn apply_pty_env_without_a_session_leaves_the_session_id_absent() {
    let mut cmd = clean_builder();
    apply_pty_env(&mut cmd, on(), None);
    assert_eq!(cmd.get_env(SESSION), None);
}

#[test]
fn inherited_terminal_identity_passes_through() {
    let mut cmd = clean_builder();
    cmd.env("TERM_PROGRAM", "ghostty");
    apply_pty_env(&mut cmd, on(), Some("s1"));
    assert_eq!(cmd.get_env("TERM_PROGRAM"), Some(OsStr::new("ghostty")));
}

#[test]
fn apply_pty_env_does_not_invent_a_term_program() {
    let mut cmd = clean_builder();
    cmd.env_remove("TERM_PROGRAM");
    apply_pty_env(&mut cmd, on(), None);
    assert_eq!(cmd.get_env("TERM_PROGRAM"), None);
}

#[test]
fn apply_pty_env_drops_the_launching_claude_session_and_keeps_user_settings() {
    let identity = [
        "CLAUDECODE",
        "CLAUDE_CODE_SESSION_ID",
        "CLAUDE_CODE_CHILD_SESSION",
        "CLAUDE_CODE_ENTRYPOINT",
        "CLAUDE_CODE_MESSAGING_SOCKET",
        "CLAUDE_CODE_MESSAGING_TOKEN",
        "CLAUDE_CODE_BRIDGE_SESSION_ID",
        "CLAUDE_PID",
    ];
    let mut cmd = clean_builder();
    for key in identity {
        cmd.env(key, "outer");
    }
    cmd.env("CLAUDE_CODE_USE_BEDROCK", "1");

    apply_pty_env(&mut cmd, on(), Some("s1"));

    let leaked: Vec<&str> = identity
        .into_iter()
        .filter(|key| cmd.get_env(key).is_some())
        .collect();
    assert_eq!(leaked, Vec::<&str>::new());
    assert_eq!(
        cmd.get_env("CLAUDE_CODE_USE_BEDROCK"),
        Some(OsStr::new("1"))
    );
}

#[test]
fn apply_pty_env_without_a_session_drops_an_inherited_session_id() {
    let mut cmd = clean_builder();
    cmd.env(SESSION, "outer");

    apply_pty_env(&mut cmd, on(), None);

    assert_eq!(cmd.get_env(SESSION), None);
}
