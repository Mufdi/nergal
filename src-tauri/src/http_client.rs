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

/// The CA roots come from the system, so building a client fails on a machine without them. That is
/// only reproducible in a process of its own.
#[cfg(all(test, target_os = "linux"))]
pub(crate) mod without_roots {
    const MARKER: &str = "NERGAL_TEST_NO_ROOTS";

    /// Runs `test` again in a child whose CA file does not exist; true inside that child.
    pub(crate) fn in_child(test: &str) -> bool {
        if std::env::var_os(MARKER).is_some() {
            return true;
        }
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", test])
            .env(MARKER, "1")
            .env("SSL_CERT_FILE", "/nonexistent/ca.pem")
            .env_remove("SSL_CERT_DIR")
            .output()
            .unwrap();
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(
            output.status.success() && stdout.contains("1 passed"),
            "{stdout}{}",
            String::from_utf8_lossy(&output.stderr)
        );
        false
    }
}
