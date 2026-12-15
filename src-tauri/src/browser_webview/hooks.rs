pub trait ChildHooks: Send + Sync {
    // Read only by the GTK host of FRI-694.
    #[allow(dead_code)]
    fn on_new_window(&self, tab_id: &str, url: &str) -> bool;
    fn on_close_all(&self);
}

pub struct NoHooks;

impl ChildHooks for NoHooks {
    fn on_new_window(&self, _tab_id: &str, _url: &str) -> bool {
        false
    }

    fn on_close_all(&self) {}
}
