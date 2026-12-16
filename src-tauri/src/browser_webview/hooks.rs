pub trait ChildHooks: Send + Sync {
    fn on_new_window(&self, tab_id: &str, url: &str) -> bool;
    fn on_close_all(&self);
}
