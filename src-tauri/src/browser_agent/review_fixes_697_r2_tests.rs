use std::cell::Cell;

use serde_json::json;
use webkit2gtk::glib::VariantDict;

use super::access::BrowserAgentAccess;
use super::app_host::{Hold, LeaseBook, make_live_under};
use super::calls::{CONSOLE_NAME, console_call, evaluate_script};
use super::engine_args::prepare_main_world;
use super::engine_error::classify_failure;
use super::host::HostError;
use super::lease_settle::hold_while_current;
use crate::browser_webview::fake_host::rig;
use crate::browser_webview::registry::EntryState;

const URL: &str = "https://a.test/";

#[test]
fn the_console_body_parses_nothing_and_names_the_recorder_literally() {
    let call = console_call(&json!({"after": 3, "limit": 10, "level": "warn"}));

    assert!(!call.body.contains("JSON"), "{}", call.body);
    assert!(
        call.body
            .contains(&format!("window.{CONSOLE_NAME}.readCapped(")),
        "{}",
        call.body
    );
    assert!(!call.body.contains("window[name]"), "{}", call.body);
    assert_eq!(call.world, None);
}

#[test]
fn console_arguments_travel_as_numbers_and_strings_with_an_absent_level_left_out() {
    let with_level = console_call(&json!({"after": 3, "limit": 10, "level": "warn"}));
    let without = console_call(&json!({}));

    assert_eq!(
        with_level.args,
        json!({"after": 3.0, "limit": 10.0, "level": "warn"})
    );
    assert!(with_level.body.contains("(after, level, limit)"));
    assert_eq!(without.args, json!({"after": 0.0, "limit": 50.0}));
    assert!(without.body.contains("(after, null, limit)"));
}

#[test]
fn the_main_world_carrier_holds_the_values_themselves_and_no_parse_prefix() {
    let call = console_call(&json!({"after": 7, "limit": 5, "level": "error"}));

    let (body, variant) = prepare_main_world(&call.body, &call.args).expect("valid arguments");

    assert!(!body.contains("JSON"), "{body}");
    let dict = VariantDict::new(Some(&variant.expect("a dictionary")));
    assert_eq!(
        dict.lookup_value("after", None)
            .and_then(|v| v.get::<f64>()),
        Some(7.0)
    );
    assert_eq!(
        dict.lookup_value("level", None)
            .and_then(|v| v.str().map(str::to_string)),
        Some("error".to_string())
    );
    assert!(dict.lookup_value("__nergalArgs", None).is_none());
}

#[test]
fn the_main_world_carrier_refuses_a_value_the_engine_cannot_take() {
    assert!(prepare_main_world("return 1", &json!({"flag": true})).is_err());
    assert!(prepare_main_world("return 1", &json!({"a b": 1})).is_err());
}

#[test]
fn the_evaluate_body_rethrows_through_the_recorders_own_error_builder() {
    let script = evaluate_script("return 1");

    assert!(script.contains("catch (error)"), "{script}");
    assert!(
        script.contains(&format!("window.{CONSOLE_NAME}.scriptError(error)")),
        "{script}"
    );
    assert!(script.contains("script error: "), "{script}");
}

#[test]
fn a_long_engine_message_is_cut_before_it_becomes_an_error() {
    let long = format!("script error: {}", "A".repeat(20_000));

    let HostError::Engine(text) = classify_failure(&long) else {
        panic!("a prefixed message is a script error");
    };

    assert!(text.len() <= 4096, "{}", text.len());
    assert!(text.starts_with("script error: "));
}

#[test]
fn the_cut_never_splits_a_character() {
    let long = "é".repeat(5000);

    let HostError::Engine(text) = classify_failure(&long) else {
        panic!("an engine error");
    };

    assert!(text.len() <= 4096);
    assert!(text.chars().all(|c| c == 'é'));
}

#[test]
fn a_prefixed_copy_of_the_vanished_document_sentence_is_a_script_error() {
    let message = "script error: Completion handler for function call is no longer reachable";

    assert!(matches!(classify_failure(message), HostError::Engine(_)));
}

#[test]
fn a_call_that_added_nothing_gives_nothing_back() {
    let access = BrowserAgentAccess::new();
    access.grant("s1");
    let stale = access.admit("s1").expect("admitted").generation;
    access.revoke("s1");
    access.grant("s1");
    let released = Cell::new(0);

    let kept = hold_while_current(
        &access,
        "s1",
        "bt-1",
        stale,
        || false,
        || released.set(released.get() + 1),
    );

    assert!(!kept);
    assert_eq!(released.get(), 0);
}

#[test]
fn a_superseded_generation_leaves_the_newer_calls_lease_and_view_alone() {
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
        data_dir.clone(),
        "s1",
        "bt-1",
        URL,
    )
    .expect("the newer call builds the tab");
    assert_eq!(rig.registry.agent_leases("bt-1"), 1);

    let stale = Hold {
        access: &access,
        generation: older,
    };
    let result = make_live_under(
        &rig.env,
        &rig.db,
        &leases,
        Some(&stale),
        data_dir,
        "s1",
        "bt-1",
        URL,
    );

    assert!(
        matches!(result, Err(HostError::Unavailable(_))),
        "{result:?}"
    );
    assert_eq!(rig.registry.agent_leases("bt-1"), 1);
    assert_eq!(rig.registry.state("bt-1"), Some(EntryState::Live));
}
