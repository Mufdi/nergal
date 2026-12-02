use super::*;
use anyhow::Result;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct SessionLayout {
    pub version: u32,
    pub panes: Vec<String>,
    pub focused_index: usize,
    pub tabs: Vec<String>,
}

impl SessionLayout {
    pub fn validate(&self) -> Result<()> {
        Ok(())
    }
}

impl Database {
    pub fn get_session_layout(&self) -> Result<Option<SessionLayout>> {
        Ok(None)
    }

    pub fn set_session_layout(&self, _layout: &SessionLayout) -> Result<()> {
        Ok(())
    }
}

#[cfg(test)]
#[path = "session_layout_tests.rs"]
mod tests;
