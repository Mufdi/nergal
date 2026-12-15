use serde_json::json;

use super::tabs::{AgentTabs, Mirror, MirrorTab, Render, resolve_target, switch_target, tabs_list};

fn tab(id: &str, url: &str) -> MirrorTab {
    MirrorTab {
        tab_id: id.into(),
        url: url.into(),
        title: format!("title of {id}"),
        render: Render::Webview,
    }
}

fn mirror(active: &str, tabs: &[MirrorTab]) -> Mirror {
    Mirror {
        active_tab_id: Some(active.into()),
        tabs: tabs.to_vec(),
    }
}

fn agent(target: Option<&str>, opened: &[&str]) -> AgentTabs {
    AgentTabs {
        target: target.map(str::to_string),
        opened: opened.iter().map(|t| t.to_string()).collect(),
    }
}

const A: &str = "http://localhost:5173/";

#[test]
fn a_new_tab_becomes_the_target() {
    let mirror = mirror(
        "bt-1",
        &[tab("bt-1", A), tab("bt-9", "http://localhost:3000/")],
    );

    let target = resolve_target(&mirror, &agent(Some("bt-9"), &["bt-9"])).unwrap();

    assert_eq!(target.tab_id, "bt-9");
}

#[test]
fn the_target_falls_back_to_the_user_tab_when_it_leaves_the_mirror() {
    let mirror = mirror("bt-1", &[tab("bt-1", A)]);

    let target = resolve_target(&mirror, &agent(Some("bt-9"), &["bt-9"])).unwrap();

    assert_eq!(target.tab_id, "bt-1");
}

#[test]
fn the_active_tab_is_the_default() {
    let mirror = mirror("bt-2", &[tab("bt-1", A), tab("bt-2", A)]);

    let target = resolve_target(&mirror, &AgentTabs::default()).unwrap();

    assert_eq!(target.tab_id, "bt-2");
    assert_eq!(target.url, A);
}

#[test]
fn the_target_follows_the_tab_the_user_switches_to() {
    let tabs = [tab("bt-1", A), tab("bt-3", A)];

    let first = resolve_target(&mirror("bt-1", &tabs), &AgentTabs::default()).unwrap();
    let after = resolve_target(&mirror("bt-3", &tabs), &AgentTabs::default()).unwrap();

    assert_eq!(
        (first.tab_id.as_str(), after.tab_id.as_str()),
        ("bt-1", "bt-3")
    );
}

#[test]
fn no_tab_means_no_browser_tab() {
    let error = resolve_target(&Mirror::default(), &AgentTabs::default()).unwrap_err();

    assert_eq!(error.reason, "no_browser_tab");
}

#[test]
fn a_blank_tab_is_not_a_target() {
    let mirror = mirror("bt-1", &[tab("bt-1", "about:blank")]);

    let error = resolve_target(&mirror, &AgentTabs::default()).unwrap_err();

    assert_eq!(error.reason, "no_browser_tab");
    assert_eq!(
        error.hint.as_deref(),
        Some("the tab is blank; call browser_navigate first")
    );
}

#[test]
fn an_iframe_fallback_tab_is_unavailable() {
    let mut iframe = tab("bt-1", A);
    iframe.render = Render::Iframe;

    let error = resolve_target(&mirror("bt-1", &[iframe]), &AgentTabs::default()).unwrap_err();

    assert_eq!(error.reason, "browser_unavailable");
}

#[test]
fn switching_to_an_unknown_tab_is_tab_not_found() {
    let mirror = mirror("bt-1", &[tab("bt-1", A)]);
    let mut agent_tabs = AgentTabs::default();

    let error = switch_target(&mirror, &mut agent_tabs, "bt-99").unwrap_err();

    assert_eq!(error.reason, "tab_not_found");
    assert_eq!(agent_tabs.target, None);
}

#[test]
fn switching_changes_the_target_and_never_the_users_tab() {
    let mirror = mirror("bt-3", &[tab("bt-1", A), tab("bt-3", A)]);
    let mut agent_tabs = agent(Some("bt-2"), &["bt-2"]);

    switch_target(&mirror, &mut agent_tabs, "bt-1").unwrap();

    assert_eq!(agent_tabs.target.as_deref(), Some("bt-1"));
    assert_eq!(mirror.active_tab_id.as_deref(), Some("bt-3"));
}

#[test]
fn the_tabs_list_marks_user_active_target_and_opened_by_agent() {
    let mirror = mirror(
        "bt-1",
        &[tab("bt-1", A), tab("bt-2", "http://localhost:3000/")],
    );

    let list = tabs_list(&mirror, &agent(Some("bt-2"), &["bt-2"]));

    assert_eq!(list["ok"], true);
    let tabs = list["tabs"].as_array().unwrap();
    assert_eq!(tabs.len(), 2);
    assert_eq!(
        tabs[0],
        json!({"tab_id": "bt-1", "url": A, "title": "title of bt-1",
               "user_active": true, "agent_target": false, "opened_by_agent": false})
    );
    assert_eq!(tabs[1]["user_active"], false);
    assert_eq!(tabs[1]["agent_target"], true);
    assert_eq!(tabs[1]["opened_by_agent"], true);
}

#[test]
fn two_opened_tabs_both_report_opened_by_agent() {
    let mirror = mirror("bt-1", &[tab("bt-1", A), tab("bt-2", A), tab("bt-3", A)]);

    let list = tabs_list(&mirror, &agent(Some("bt-3"), &["bt-2", "bt-3"]));

    let tabs = list["tabs"].as_array().unwrap();
    assert_eq!(tabs[1]["opened_by_agent"], true);
    assert_eq!(tabs[2]["opened_by_agent"], true);
    assert_eq!(tabs[0]["opened_by_agent"], false);
}
