use super::*;
use anyhow::{Result, bail};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

const MAX_PANES: usize = 16;
const MAX_TABS: usize = 500;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct SessionLayout {
    pub version: u32,
    pub panes: Vec<String>,
    pub focused_index: usize,
    pub tabs: Vec<String>,
}

impl SessionLayout {
    pub fn validate(&self) -> Result<()> {
        if self.version != 1 {
            bail!("unsupported session layout version {}", self.version);
        }
        if self.panes.len() > MAX_PANES {
            bail!("session layout has more than {MAX_PANES} panes");
        }
        if self.tabs.len() > MAX_TABS {
            bail!("session layout has more than {MAX_TABS} tabs");
        }
        let mut seen = HashSet::new();
        for id in &self.panes {
            if !seen.insert(id.as_str()) {
                bail!("session {id} appears in more than one pane");
            }
        }
        let max_focus = self.panes.len().saturating_sub(1);
        if self.focused_index > max_focus {
            bail!("focused pane index is out of range");
        }
        Ok(())
    }
}

impl Database {
    pub fn get_session_layout(&self) -> Result<Option<SessionLayout>> {
        let raw: Option<String> = self
            .conn
            .query_row("SELECT layout FROM session_layout WHERE id = 1", [], |r| {
                r.get(0)
            })
            .optional()?;
        let Some(raw) = raw else {
            return Ok(None);
        };
        let parsed = serde_json::from_str::<SessionLayout>(&raw)
            .map_err(anyhow::Error::from)
            .and_then(|layout| layout.validate().map(|()| layout));
        match parsed {
            Ok(layout) => Ok(Some(layout)),
            Err(err) => {
                tracing::warn!("ignoring unreadable saved session layout: {err:#}");
                Ok(None)
            }
        }
    }

    pub fn set_session_layout(&self, layout: &SessionLayout) -> Result<()> {
        layout.validate()?;
        let json = serde_json::to_string(layout)?;
        self.conn.execute(
            "INSERT INTO session_layout (id, layout, updated_at) VALUES (1, ?1, ?2)
             ON CONFLICT(id) DO UPDATE SET layout = excluded.layout, updated_at = excluded.updated_at",
            params![json, now_secs()],
        )?;
        Ok(())
    }
}

#[cfg(test)]
#[path = "session_layout_tests.rs"]
mod tests;
