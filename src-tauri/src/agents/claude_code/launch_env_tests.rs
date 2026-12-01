use super::*;

const DISABLE: &str = "CLAUDE_CODE_DISABLE_AGENT_VIEW";
const TODO: &str = "CLAUDE_CODE_ENABLE_TODO_TOOLS";
const SESSION: &str = "NERGAL_SESSION_ID";

fn get<'a>(env: &'a std::collections::HashMap<String, String>, key: &str) -> Option<&'a str> {
    env.get(key).map(String::as_str)
}

#[test]
fn default_config_keeps_the_session_in_its_tab() {
    let env = cc_launch_env("s1", true);
    assert_eq!(get(&env, DISABLE), Some("1"));
    assert_eq!(get(&env, TODO), Some("1"));
    assert_eq!(get(&env, SESSION), Some("s1"));
}

#[test]
fn turning_the_setting_off_restores_claude_codes_behavior() {
    let env = cc_launch_env("s1", false);
    assert!(!env.contains_key(DISABLE));
    assert_eq!(get(&env, TODO), Some("1"));
    assert_eq!(get(&env, SESSION), Some("s1"));
}

#[test]
fn the_setting_changes_no_entry_other_than_the_disable_key() {
    let mut on = cc_launch_env("s1", true);
    on.remove(DISABLE);
    assert_eq!(on, cc_launch_env("s1", false));
}
