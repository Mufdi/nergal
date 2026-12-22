use std::collections::HashSet;

use serde::Deserialize;
use serde_json::{Value, json};

use super::error::ToolError;
use super::shape::{page_title, page_url};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Render {
    #[default]
    Webview,
    Iframe,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct MirrorTab {
    pub tab_id: String,
    pub url: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub render: Render,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct Mirror {
    pub active_tab_id: Option<String>,
    #[serde(default)]
    pub tabs: Vec<MirrorTab>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AgentTabs {
    pub target: Option<String>,
    pub opened: HashSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TabRef {
    pub tab_id: String,
    pub url: String,
}

const BLANK_HINT: &str = "the tab is blank; call browser_navigate first";

fn effective_target<'a>(mirror: &'a Mirror, agent: &AgentTabs) -> Option<&'a MirrorTab> {
    let in_mirror = |id: &str| mirror.tabs.iter().find(|tab| tab.tab_id == id);
    agent
        .target
        .as_deref()
        .and_then(in_mirror)
        .or_else(|| mirror.active_tab_id.as_deref().and_then(in_mirror))
}

fn is_blank(url: &str) -> bool {
    url.is_empty() || url == "about:blank"
}

pub fn resolve_target(mirror: &Mirror, agent: &AgentTabs) -> Result<TabRef, ToolError> {
    let Some(tab) = effective_target(mirror, agent) else {
        return Err(ToolError::no_browser_tab("the session has no browser tab")
            .with_hint("call browser_navigate with a URL to open one"));
    };
    if is_blank(&tab.url) {
        return Err(ToolError::no_browser_tab("the target tab is blank").with_hint(BLANK_HINT));
    }
    if tab.render == Render::Iframe {
        return Err(ToolError::browser_unavailable(
            "the tab renders in the basic view, which agents cannot drive",
        )
        .with_hint("open the page in a new tab with browser_navigate and new_tab"));
    }
    Ok(TabRef {
        tab_id: tab.tab_id.clone(),
        url: tab.url.clone(),
    })
}

pub fn tabs_list(mirror: &Mirror, agent: &AgentTabs) -> Value {
    let target = effective_target(mirror, agent).map(|tab| tab.tab_id.as_str());
    let tabs: Vec<Value> = mirror
        .tabs
        .iter()
        .map(|tab| {
            json!({
                "tab_id": tab.tab_id,
                "url": page_url(&tab.url),
                "title": page_title(&tab.title),
                "user_active": mirror.active_tab_id.as_deref() == Some(tab.tab_id.as_str()),
                "agent_target": target == Some(tab.tab_id.as_str()),
                "opened_by_agent": agent.opened.contains(&tab.tab_id),
            })
        })
        .collect();
    json!({"ok": true, "untrusted": true, "tabs": tabs})
}

pub fn switch_target(
    mirror: &Mirror,
    agent: &mut AgentTabs,
    tab_id: &str,
) -> Result<(), ToolError> {
    if !mirror.tabs.iter().any(|tab| tab.tab_id == tab_id) {
        return Err(
            ToolError::tab_not_found(format!("this session has no tab `{tab_id}`"))
                .with_hint("call browser_tabs with action list to see the tab ids"),
        );
    }
    agent.target = Some(tab_id.to_string());
    Ok(())
}
