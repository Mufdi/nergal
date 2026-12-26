/// The address to load after a web process crash. Its query tells the new interface load that
/// a failure caused it.
pub fn crash_reload_address(current: &str) -> Option<String> {
    let mut address = url::Url::parse(current).ok()?;
    address.set_query(Some("nergal-reload=crash"));
    Some(address.into())
}

#[cfg(test)]
#[path = "ui_reload_tests.rs"]
mod tests;
