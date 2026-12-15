use url::Url;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PolicyError {
    #[error("tab id is not a valid webview label suffix")]
    InvalidTabId,
}

pub fn allow_navigation(_url: &Url, _dev_url: Option<&Url>, _is_dev: bool) -> bool {
    false
}

pub fn is_app_origin(_url: &Url, _dev_url: Option<&Url>, _is_dev: bool) -> bool {
    false
}

pub fn label_for_tab(_tab_id: &str) -> Result<String, PolicyError> {
    Ok(String::new())
}

pub fn tab_for_label(_label: &str) -> Option<String> {
    None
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

    pub fn allows(&self, _url: &Url) -> bool {
        false
    }
}
