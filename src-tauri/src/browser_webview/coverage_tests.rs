use crate::ctl::coverage::{Coverage, TAURI_COMMANDS, parse_handler_names};

const COMMANDS: [&str; 15] = [
    "browser_webview_supported",
    "browser_webview_open",
    "browser_webview_set_state",
    "browser_webview_navigate",
    "browser_webview_history",
    "browser_webview_focus",
    "browser_webview_focus_host",
    "browser_webview_hold_page_focus",
    "browser_webview_release_page_focus",
    "browser_webview_set_key_intercepts",
    "browser_webview_release_focus",
    "browser_webview_close",
    "browser_webview_close_session",
    "browser_webview_close_all",
    "browser_webview_app_port",
];

#[test]
fn every_webview_command_has_one_not_agent_facing_ledger_row() {
    for name in COMMANDS {
        let rows: Vec<_> = TAURI_COMMANDS.iter().filter(|(n, _)| *n == name).collect();

        assert_eq!(rows.len(), 1, "{name} needs exactly one TAURI_COMMANDS row");
        match rows[0].1 {
            Coverage::NotAgentFacing(reason) => {
                assert!(!reason.trim().is_empty(), "{name} needs a reason")
            }
            other => panic!("{name} must be NotAgentFacing, got {other:?}"),
        }
    }
}

#[test]
fn every_webview_command_is_registered_in_generate_handler() {
    let handlers = parse_handler_names(include_str!("../lib.rs"));

    for name in COMMANDS {
        let registered = handlers.iter().filter(|h| h.as_str() == name).count();

        assert_eq!(
            registered, 1,
            "{name} must appear once in generate_handler!"
        );
    }
}
