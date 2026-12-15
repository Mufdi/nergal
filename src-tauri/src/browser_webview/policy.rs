use url::Url;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PolicyError {
    #[error("tab id is not a valid webview label suffix")]
    InvalidTabId,
}

const LABEL_PREFIX: &str = "browser-";
const MAX_TAB_ID_LEN: usize = 64;

// Read only by the GTK host of FRI-694.
#[allow(dead_code)]
pub fn allow_navigation(url: &Url, dev_url: Option<&Url>, is_dev: bool) -> bool {
    if is_app_origin(url, dev_url, is_dev) {
        return false;
    }
    match url.scheme() {
        "http" | "https" | "blob" | "data" => true,
        "about" => matches!(url.path(), "blank" | "srcdoc"),
        _ => false,
    }
}

// Read only by the GTK host of FRI-694.
#[allow(dead_code)]
pub fn is_app_origin(url: &Url, dev_url: Option<&Url>, is_dev: bool) -> bool {
    match url.scheme() {
        "tauri" => true,
        "http" | "https" if url.host_str() == Some("tauri.localhost") => true,
        _ => {
            is_dev
                && dev_url.is_some_and(|dev| {
                    url.scheme() == dev.scheme()
                        && url.host_str() == dev.host_str()
                        && url.port_or_known_default() == dev.port_or_known_default()
                })
        }
    }
}

fn is_safe_tab_id(tab_id: &str) -> bool {
    !tab_id.is_empty()
        && tab_id.len() <= MAX_TAB_ID_LEN
        && tab_id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

pub fn label_for_tab(tab_id: &str) -> Result<String, PolicyError> {
    if is_safe_tab_id(tab_id) {
        Ok(format!("{LABEL_PREFIX}{tab_id}"))
    } else {
        Err(PolicyError::InvalidTabId)
    }
}

// Read only by the GTK host of FRI-694.
#[allow(dead_code)]
pub fn tab_for_label(label: &str) -> Option<String> {
    label
        .strip_prefix(LABEL_PREFIX)
        .filter(|tab_id| is_safe_tab_id(tab_id))
        .map(str::to_string)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NavPolicy {
    pub dev_url: Option<Url>,
    pub is_dev: bool,
}

impl NavPolicy {
    pub fn new(dev_url: Option<Url>, is_dev: bool) -> Self {
        Self { dev_url, is_dev }
    }

    // Read only by the GTK host of FRI-694.
    #[allow(dead_code)]
    pub fn allows(&self, url: &Url) -> bool {
        allow_navigation(url, self.dev_url.as_ref(), self.is_dev)
    }
}
