use super::host::PageScript;

pub trait ChildHooks: Send + Sync {
    fn on_new_window(&self, tab_id: &str, url: &str) -> bool;
    fn on_close_all(&self);

    #[allow(dead_code)]
    fn user_scripts(&self, _tab_id: &str, _session_id: &str) -> Vec<PageScript> {
        Vec::new()
    }

    #[cfg(target_os = "linux")]
    #[allow(dead_code)]
    fn on_created(&self, _tab_id: &str, _session_id: &str, _view: &webkit2gtk::WebView) {}
}
