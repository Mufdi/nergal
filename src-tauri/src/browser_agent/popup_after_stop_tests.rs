use super::shared::BrowserAgentShared;

#[test]
fn a_popup_reported_after_stop_neither_targets_nor_pins() {
    let shared = BrowserAgentShared::new();
    shared.access.grant("s1");
    shared.access.revoke("s1");

    shared.tab_opened("s1", "bt-1", "bt-2", "https://a.test/");

    assert_eq!(shared.agent_tabs("s1").target, None);
    assert!(shared.pinned().is_empty());
}

#[test]
fn a_popup_reported_while_the_permission_is_on_still_targets() {
    let shared = BrowserAgentShared::new();
    shared.access.grant("s1");

    shared.tab_opened("s1", "bt-1", "bt-2", "https://a.test/");

    assert_eq!(shared.agent_tabs("s1").target.as_deref(), Some("bt-2"));
}
