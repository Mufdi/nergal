use super::tool_definitions;

fn description() -> String {
    tool_definitions()
        .iter()
        .find(|tool| tool["name"] == "ctl")
        .and_then(|tool| tool["description"].as_str())
        .unwrap_or_default()
        .to_string()
}

#[test]
fn the_ctl_description_names_the_git_and_file_domains() {
    let text = description();

    for domain in [
        "git",
        "pull requests",
        "plans",
        "annotations",
        "tasks",
        "files",
    ] {
        assert!(text.contains(domain), "{domain}: {text}");
    }
}

#[test]
fn still_running_points_to_the_activity_log_and_not_only_to_the_session_list() {
    let text = description();

    assert!(text.contains("activity.list"), "{text}");
    assert!(
        !text.contains("check `session.list` before retrying"),
        "{text}"
    );
}
