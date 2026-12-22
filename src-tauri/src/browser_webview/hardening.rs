pub const PAGE_FOCUS_EVENT: &str = "browser:page-focus";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SandboxPlan {
    Enable,
    Skip,
}

/// WebKit's sandbox spawns the web process through bubblewrap, so enabling it without
/// the binary would make every page fail to load.
pub fn sandbox_plan(bwrap_available: bool) -> SandboxPlan {
    if bwrap_available {
        SandboxPlan::Enable
    } else {
        SandboxPlan::Skip
    }
}

pub fn page_focus_payload(tab_id: &str) -> serde_json::Value {
    serde_json::json!({ "tab_id": tab_id })
}
