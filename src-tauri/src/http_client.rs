/// reqwest is built without a crypto provider, because its default one needs a C toolchain.
/// Every client comes from here: building one before the provider is installed panics.
// ring is deprecated for lacking post-quantum key exchange, which the replaced TLS setup lacked too.
#[allow(clippy::disallowed_methods, deprecated)]
pub(crate) fn builder() -> reqwest::ClientBuilder {
    if rustls::crypto::CryptoProvider::get_default().is_none() {
        // Fails only when another caller installed one first.
        let _ = rustls::crypto::ring::default_provider().install_default();
    }
    reqwest::Client::builder()
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_client_builds_with_the_ring_provider_and_the_system_roots() {
        super::builder().build().unwrap();
    }
}
