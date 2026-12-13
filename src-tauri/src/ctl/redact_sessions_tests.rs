use super::args_summary;
use serde_json::json;

fn longest_run(summary: &str, ch: char) -> usize {
    let mut best = 0;
    let mut run = 0;
    for c in summary.chars() {
        if c == ch {
            run += 1;
            best = best.max(run);
        } else {
            run = 0;
        }
    }
    best
}

#[test]
fn a_long_text_is_cut_to_80_characters() {
    let summary = args_summary(
        "session.send",
        &json!({"session_id": "S1", "text": "t".repeat(500)}),
    );

    assert!(longest_run(&summary, 't') <= 80, "{summary}");
    assert!(summary.contains("S1"));
}

#[test]
fn message_and_prompt_are_cut_to_80_characters() {
    for key in ["message", "prompt"] {
        let summary = args_summary("session.resume", &json!({key: "m".repeat(300)}));

        assert!(longest_run(&summary, 'm') <= 80, "{key}: {summary}");
    }
}

#[test]
fn the_activity_log_keeps_the_label_and_40_characters_of_an_env_shell_command() {
    let summary = args_summary(
        "session.create",
        &json!({
            "workspace_id": "W1",
            "name": "x",
            "env_shells": [{"label": "dev server", "command": "c".repeat(200)}]
        }),
    );

    assert!(summary.contains("dev server"), "{summary}");
    assert!(longest_run(&summary, 'c') <= 40, "{summary}");
    assert!(longest_run(&summary, 'c') >= 10, "{summary}");
}

#[test]
fn suggestions_are_shown_like_env_shells() {
    let summary = args_summary(
        "workspace.set-env-shells",
        &json!({"workspace_id": "W1", "suggestions": [{"label": "tests", "command": "z".repeat(120)}]}),
    );

    assert!(summary.contains("tests"), "{summary}");
    assert!(longest_run(&summary, 'z') <= 40, "{summary}");
}

#[test]
fn a_reorder_list_is_shown_as_a_count() {
    let ids: Vec<String> = (0..12)
        .map(|i| format!("workspace-identifier-{i}"))
        .collect();

    let summary = args_summary("workspace.reorder", &json!({"ordered_ids": ids}));

    assert!(!summary.contains("workspace-identifier-3"), "{summary}");
    assert!(summary.contains("12"), "{summary}");
}

#[test]
fn a_search_query_is_cut_to_its_length_limit() {
    let summary = args_summary(
        "session.search-output",
        &json!({"session_id": "S1", "query": "q".repeat(400)}),
    );

    assert!(longest_run(&summary, 'q') <= 80, "{summary}");
}
