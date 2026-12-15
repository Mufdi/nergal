use std::sync::Arc;

use anyhow::Result;

use super::bounds::Rect;
use super::host::{ChildEvents, ChildHost, CreateSpec, HistoryAction};
use super::visibility::Visibility;

/// Linux wires this host too until the GTK layout lands, so the panel keeps the iframe.
pub struct UnsupportedHost;

pub fn supported() -> bool {
    false
}

fn unsupported<T>() -> Result<T> {
    anyhow::bail!("native browser webviews are unsupported on this platform")
}

impl ChildHost for UnsupportedHost {
    fn create(&self, _spec: &CreateSpec, _events: Arc<dyn ChildEvents>) -> Result<()> {
        unsupported()
    }

    fn apply(&self, _label: &str, _visibility: Visibility, _rect: Rect) -> Result<()> {
        unsupported()
    }

    fn navigate(&self, _label: &str, _url: &str) -> Result<()> {
        unsupported()
    }

    fn history(&self, _label: &str, _action: HistoryAction) -> Result<()> {
        unsupported()
    }

    fn close(&self, _label: &str) -> Result<()> {
        Ok(())
    }

    fn focus(&self, _label: &str) -> Result<()> {
        unsupported()
    }

    fn focus_host(&self) -> Result<()> {
        unsupported()
    }

    fn window_active(&self) -> bool {
        false
    }
}
