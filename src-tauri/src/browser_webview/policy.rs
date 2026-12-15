use url::Url;

use super::crash_budget::crash_page_url;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PolicyError {
    #[error("tab id is not a valid webview label suffix")]
    InvalidTabId,
}

const LABEL_PREFIX: &str = "browser-";
const MAX_TAB_ID_LEN: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameKind {
    Main,
    Sub,
}

/// A page the user sees as the site must not be a `data:` or `blob:` document the site
/// wrote itself, so the main frame only takes Nergal's own crash page from those schemes.
pub fn allow_navigation_in(
    url: &Url,
    dev_url: Option<&Url>,
    is_dev: bool,
    frame: FrameKind,
) -> bool {
    if !allow_navigation(url, dev_url, is_dev) {
        return false;
    }
    if frame == FrameKind::Main && matches!(url.scheme(), "data" | "blob") {
        return Url::parse(&crash_page_url()).is_ok_and(|crash| &crash == url);
    }
    true
}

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

pub fn is_app_origin(url: &Url, dev_url: Option<&Url>, is_dev: bool) -> bool {
    match url.scheme() {
        "tauri" => true,
        "http" | "https" if url.host_str() == Some("tauri.localhost") => true,
        _ => {
            is_dev
                && dev_url.is_some_and(|dev| {
                    url.scheme() == dev.scheme()
                        && same_host(url, dev)
                        && url.port_or_known_default() == dev.port_or_known_default()
                })
        }
    }
}

fn is_loopback(url: &Url) -> bool {
    match url.host() {
        Some(url::Host::Domain(name)) => name.eq_ignore_ascii_case("localhost"),
        Some(url::Host::Ipv4(ip)) => ip.is_loopback(),
        Some(url::Host::Ipv6(ip)) => ip.is_loopback(),
        None => false,
    }
}

fn same_host(url: &Url, dev: &Url) -> bool {
    if is_loopback(url) && is_loopback(dev) {
        return true;
    }
    url.host_str() == dev.host_str()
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

// The registry resolves labels to tabs; only tests call this pure inverse.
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

    pub fn allows(&self, url: &Url) -> bool {
        self.allows_in(url, FrameKind::Main)
    }

    /// A navigation action does not say which frame it targets, so it takes the subframe
    /// rule and the response decision, which does know, keeps `data:`/`blob:` out of the
    /// main frame.
    pub fn allows_action(&self, url: &Url) -> bool {
        self.allows_in(url, FrameKind::Sub)
    }

    pub fn allows_in(&self, url: &Url, frame: FrameKind) -> bool {
        allow_navigation_in(url, self.dev_url.as_ref(), self.is_dev, frame)
    }
}
