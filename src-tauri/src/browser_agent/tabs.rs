use std::collections::HashSet;

use serde::Deserialize;
use serde_json::{Value, json};

use super::error::ToolError;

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

pub fn resolve_target(_mirror: &Mirror, _agent: &AgentTabs) -> Result<TabRef, ToolError> {
    Ok(TabRef {
        tab_id: String::new(),
        url: String::new(),
    })
}

pub fn tabs_list(_mirror: &Mirror, _agent: &AgentTabs) -> Value {
    json!({})
}

pub fn switch_target(
    _mirror: &Mirror,
    _agent: &mut AgentTabs,
    _tab_id: &str,
) -> Result<(), ToolError> {
    Ok(())
}
