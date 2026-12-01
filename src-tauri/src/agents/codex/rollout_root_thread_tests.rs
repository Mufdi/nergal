use super::*;

fn meta(extra: serde_json::Value) -> String {
    let mut payload = serde_json::json!({ "id": "t-1", "cwd": "/repo" });
    for (k, v) in extra.as_object().unwrap() {
        payload[k] = v.clone();
    }
    serde_json::json!({ "type": "session_meta", "payload": payload }).to_string()
}

fn is_root(extra: serde_json::Value) -> bool {
    parse_session_meta(&meta(extra)).unwrap().is_root
}

#[test]
fn a_tui_root_thread_with_source_cli_is_root() {
    assert!(is_root(serde_json::json!({ "source": "cli" })));
}

#[test]
fn the_other_string_sources_are_root() {
    for source in ["vscode", "exec", "mcp"] {
        assert!(is_root(serde_json::json!({ "source": source })), "{source}");
    }
}

#[test]
fn a_rollout_without_source_or_thread_source_is_root() {
    assert!(is_root(serde_json::json!({})));
}

#[test]
fn a_review_subagent_without_a_parent_id_is_not_root() {
    assert!(!is_root(
        serde_json::json!({ "source": { "subagent": "review" } })
    ));
}

#[test]
fn a_compact_subagent_without_a_parent_id_is_not_root() {
    assert!(!is_root(
        serde_json::json!({ "source": { "subagent": "compact" } })
    ));
}

#[test]
fn a_thread_spawn_subagent_is_not_root() {
    let source = serde_json::json!({
        "subagent": { "thread_spawn": { "parent_thread_id": "t-0", "depth": 1 } }
    });

    assert!(!is_root(serde_json::json!({ "source": source })));
}

#[test]
fn an_object_source_of_any_other_kind_is_not_root() {
    assert!(!is_root(serde_json::json!({ "source": { "custom": "x" } })));
    assert!(!is_root(
        serde_json::json!({ "source": { "internal": "memory_consolidation" } })
    ));
}

#[test]
fn a_parent_thread_id_is_not_root_even_with_source_cli() {
    assert!(!is_root(
        serde_json::json!({ "source": "cli", "parent_thread_id": "t-0" })
    ));
}

#[test]
fn a_null_parent_thread_id_does_not_make_a_thread_a_child() {
    assert!(is_root(
        serde_json::json!({ "source": "cli", "parent_thread_id": null })
    ));
}

#[test]
fn thread_source_user_with_source_cli_is_root() {
    assert!(is_root(
        serde_json::json!({ "source": "cli", "thread_source": "user" })
    ));
}

#[test]
fn a_non_user_thread_source_is_not_root() {
    for thread_source in [
        "guardian_review",
        "subagent",
        "memory_consolidation",
        "some_feature",
    ] {
        assert!(
            !is_root(serde_json::json!({ "source": "cli", "thread_source": thread_source })),
            "{thread_source}"
        );
    }
}
