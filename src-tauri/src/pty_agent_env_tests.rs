use super::apply_agent_env;
use portable_pty::CommandBuilder;
use std::collections::HashMap;
use std::ffi::OsStr;

const DISABLE: &str = "CLAUDE_CODE_DISABLE_AGENT_VIEW";
const OTHER: &str = "NERGAL_TEST_AGENT_ENV_OTHER";

fn agent_env() -> HashMap<String, String> {
    HashMap::from([
        (DISABLE.to_string(), "1".to_string()),
        (OTHER.to_string(), "x".to_string()),
    ])
}

fn clean_builder() -> CommandBuilder {
    let mut cmd = CommandBuilder::new("sh");
    cmd.env_remove(DISABLE);
    cmd.env_remove(OTHER);
    cmd
}

#[test]
fn the_agent_shell_receives_the_launch_env() {
    let mut cmd = clean_builder();
    apply_agent_env(&mut cmd, &agent_env(), true);
    assert_eq!(cmd.get_env(DISABLE), Some(OsStr::new("1")));
    assert_eq!(cmd.get_env(OTHER), Some(OsStr::new("x")));
}

#[test]
fn auxiliary_shells_get_no_agent_env() {
    let mut cmd = clean_builder();
    apply_agent_env(&mut cmd, &agent_env(), false);
    assert_eq!(cmd.get_env(DISABLE), None);
    assert_eq!(cmd.get_env(OTHER), None);
}
