use serde_json::json;

use super::access::BrowserAgentAccess;
use super::app_host::{Hold, LeaseBook, make_live_under, settle_new_view};
use super::calls::{
    CONSOLE_NAME, EVALUATION_ID, bound_reply, console_call, evaluate_script, main_world_script,
    settle_evaluation, take_script,
};
use super::host::{EngineCall, EngineValue, HostError};
use super::lease_settle::hold_while_current;
use crate::browser_webview::fake_host::rig;
use crate::browser_webview::registry::EntryState;

const URL: &str = "https://a.test/";

#[test]
fn the_evaluate_script_hands_its_value_to_the_recorder_and_returns_a_constant() {
    let script = evaluate_script("return document.title");

    assert!(
        script.contains(&format!("{EVALUATION_ID}, __nergalRecorder.capture(")),
        "{script}"
    );
    assert!(
        script.contains(&format!("fail({EVALUATION_ID}, error)")),
        "{script}"
    );
    assert!(script.trim_end().ends_with("return 0;"), "{script}");
    assert!(
        !script.contains("return __nergalRecorder.capture"),
        "{script}"
    );
}

#[test]
fn the_take_script_reads_one_call_through_a_primitive() {
    let script = take_script(41);

    assert!(
        script.contains(&format!("window.{CONSOLE_NAME}.take(41)")),
        "{script}"
    );
    assert!(
        script.contains(&format!("typeof window.{CONSOLE_NAME}")),
        "{script}"
    );
}

#[test]
fn a_kept_value_comes_back_as_the_json_text() {
    assert_eq!(
        settle_evaluation("v{\"a\":1}"),
        Ok(EngineValue::Json("{\"a\":1}".to_string()))
    );
    assert_eq!(settle_evaluation("u"), Ok(EngineValue::Undefined));
}

#[test]
fn a_kept_error_is_an_engine_error_with_its_text() {
    assert_eq!(
        settle_evaluation("escript error: boom"),
        Err(HostError::Engine("script error: boom".to_string()))
    );
}

#[test]
fn a_missing_recorder_or_a_missing_result_is_an_engine_error() {
    for text in ["m", "x", "", "?whatever"] {
        assert!(
            matches!(settle_evaluation(text), Err(HostError::Engine(_))),
            "{text:?}"
        );
    }
    let HostError::Engine(message) = settle_evaluation("m").unwrap_err() else {
        panic!("an engine error");
    };
    assert!(message.contains("not installed"), "{message}");
}

#[test]
fn a_reply_over_the_limit_is_refused_whatever_the_recorder_was_supposed_to_send() {
    assert!(bound_reply("A".repeat(1000)).is_ok());
    assert!(matches!(
        bound_reply("A".repeat(5 * 1024 * 1024)),
        Err(HostError::Engine(_))
    ));
}

#[test]
fn the_console_runs_as_one_synchronous_script_with_its_arguments_inlined() {
    let call = console_call(&json!({"after": 3, "limit": 10, "level": "warn"}));

    let script = main_world_script(&call).expect("a script");

    assert!(
        script.starts_with("(function (after, level, limit) {"),
        "{script}"
    );
    assert!(script.ends_with("})(3, \"warn\", 10)"), "{script}");
    assert!(script.contains(&format!("window.{CONSOLE_NAME}.readCapped(")));
}

#[test]
fn an_absent_level_leaves_the_parameter_out() {
    let script = main_world_script(&console_call(&json!({}))).expect("a script");

    assert!(script.starts_with("(function (after, limit) {"), "{script}");
    assert!(script.ends_with("})(0, 50)"), "{script}");
    assert!(
        script.contains("readCapped(after, null, limit)"),
        "{script}"
    );
}

#[test]
fn agent_text_never_becomes_script_text_through_the_level() {
    let hostile = json!({"after": 0, "limit": 1, "level": "x\"); evil(); (\""});

    let call = console_call(&hostile);
    let script = main_world_script(&call).expect("a script");

    assert!(!script.contains("evil"), "{script}");
}

#[test]
fn the_script_wrapper_refuses_an_argument_it_cannot_write_as_a_literal() {
    let call = EngineCall {
        body: "return 1".to_string(),
        args: json!({"flag": true}),
        world: None,
    };

    assert!(main_world_script(&call).is_err());
}

#[test]
fn a_superseded_call_that_added_nothing_leaves_the_view_another_call_holds() {
    let rig = rig();
    let leases = LeaseBook::default();
    let access = BrowserAgentAccess::new();
    access.grant("s1");
    let older = access.admit("s1").expect("admitted").generation;
    access.revoke("s1");
    access.grant("s1");
    let newer = access.admit("s1").expect("admitted").generation;
    let data_dir = rig.platform_data_dir();
    let current = Hold {
        access: &access,
        generation: newer,
    };
    make_live_under(
        &rig.env,
        &rig.db,
        &leases,
        Some(&current),
        data_dir,
        "s1",
        "bt-1",
        URL,
    )
    .expect("the newer call builds the tab and holds it");

    let added = std::cell::Cell::new(false);
    let kept = hold_while_current(
        &access,
        "s1",
        "bt-1",
        older,
        || {
            let did = leases.hold(&rig.env, "bt-1");
            added.set(did);
            did
        },
        || leases.release(&rig.env, "bt-1"),
    );
    let result = settle_new_view(&rig.env, &leases, "bt-1", kept, added.get(), false);

    assert!(
        matches!(result, Err(HostError::Unavailable(_))),
        "{result:?}"
    );
    assert_eq!(rig.registry.agent_leases("bt-1"), 1);
    assert_eq!(rig.registry.state("bt-1"), Some(EntryState::Live));
}

#[test]
fn a_superseded_call_that_added_the_lease_gives_it_and_the_view_back() {
    let rig = rig();
    let leases = LeaseBook::default();
    let data_dir = rig.platform_data_dir();
    make_live_under(
        &rig.env, &rig.db, &leases, None, data_dir, "s1", "bt-1", URL,
    )
    .expect("the tab is built");
    assert_eq!(rig.registry.agent_leases("bt-1"), 1);

    let result = settle_new_view(&rig.env, &leases, "bt-1", false, true, false);

    assert!(result.is_err());
    assert_ne!(rig.registry.state("bt-1"), Some(EntryState::Live));
}
