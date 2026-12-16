use std::sync::Arc;

use serde_json::json;

use super::shared::{BrowserAgentShared, PopupClaim};
use crate::browser_webview::hooks::ChildHooks;
use crate::browser_webview::host::{EventEmitter, PageScript};

const RUNTIME_SOURCE: &str = include_str!("runtime.js");
const CONSOLE_SOURCE: &str = include_str!("console.js");
const CONSOLE_PLACEHOLDER: &str = "__NERGAL_CONSOLE_NAME__";
pub const RUNTIME_WORLD: &str = "nergal-agent";

/// 16 hex characters, so a page cannot guess the global that holds the recorder.
fn fresh_console_name() -> String {
    let mut name = uuid::Uuid::new_v4().simple().to_string();
    name.truncate(16);
    name
}

pub struct BrowserAgentHooks {
    shared: Arc<BrowserAgentShared>,
    emitter: Arc<dyn EventEmitter>,
}

impl BrowserAgentHooks {
    pub fn new(shared: Arc<BrowserAgentShared>, emitter: Arc<dyn EventEmitter>) -> Self {
        Self { shared, emitter }
    }
}

impl ChildHooks for BrowserAgentHooks {
    fn on_new_window(&self, tab_id: &str, url: &str) -> bool {
        match self.shared.claim_popup(tab_id) {
            PopupClaim::NotAgent => return false,
            PopupClaim::Swallow => return true,
            PopupClaim::Accept => {}
        }
        let Some(session) = self.shared.session_of_tab(tab_id) else {
            return false;
        };
        self.emitter.emit_to(
            "main",
            "browser:agent-new-window",
            json!({"session": session, "from_tab": tab_id, "url": url}),
        );
        true
    }

    fn on_close_all(&self) {
        self.shared.clear_all();
    }

    fn user_scripts(&self, tab_id: &str, _session_id: &str) -> Vec<PageScript> {
        let name = fresh_console_name();
        self.shared.set_console_name(tab_id, &name);
        vec![
            PageScript {
                source: RUNTIME_SOURCE.to_string(),
                world: Some(RUNTIME_WORLD.to_string()),
            },
            PageScript {
                source: CONSOLE_SOURCE.replace(CONSOLE_PLACEHOLDER, &name),
                world: None,
            },
        ]
    }

    #[cfg(target_os = "linux")]
    fn on_created(&self, tab_id: &str, _session_id: &str, view: &webkit2gtk::WebView) {
        use webkit2gtk::WebViewExt;

        let shared = self.shared.clone();
        let tab = tab_id.to_string();
        view.connect_web_process_terminated(move |_, _| shared.record_crash(&tab));
    }
}
