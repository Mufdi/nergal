//! The OS keystore, opened anew for every operation: a store kept for the whole run stays broken
//! after one failed connection or after the Secret Service daemon restarts.

use std::sync::Arc;

use keyring_core::api::CredentialStore;
use keyring_core::{Entry, Result};

pub(crate) type Opener = fn() -> Result<Arc<CredentialStore>>;

#[cfg(target_os = "linux")]
pub(crate) fn open() -> Result<Arc<CredentialStore>> {
    let store: Arc<CredentialStore> = zbus_secret_service_keyring_store::Store::new()?;
    Ok(store)
}

#[cfg(target_os = "macos")]
pub(crate) fn open() -> Result<Arc<CredentialStore>> {
    let store: Arc<CredentialStore> = apple_native_keyring_store::keychain::Store::new()?;
    Ok(store)
}

#[cfg(windows)]
pub(crate) fn open() -> Result<Arc<CredentialStore>> {
    let store: Arc<CredentialStore> = windows_native_keyring_store::Store::new()?;
    Ok(store)
}

#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
pub(crate) fn open() -> Result<Arc<CredentialStore>> {
    Err(keyring_core::Error::NoDefaultStore)
}

pub(crate) fn entry(service: &str, user: &str) -> Result<Entry> {
    entry_in(open, service, user)
}

pub(crate) fn entry_in(open: Opener, service: &str, user: &str) -> Result<Entry> {
    open()?.build(service, user, None)
}
