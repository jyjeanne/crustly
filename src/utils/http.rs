//! The HTTP client every request of Crustly starts from.

use std::sync::OnceLock;

/// Use this instead of `reqwest::Client::builder()`.
///
/// rustls refuses to make a client when the system has no root certificate, as
/// in a minimal container, even for a model server reached over plain HTTP.
/// There, the client trusts no certificate: HTTP works and HTTPS fails when it
/// connects.
pub fn client_builder() -> reqwest::ClientBuilder {
    static HAS_ROOTS: OnceLock<bool> = OnceLock::new();
    let builder = reqwest::Client::builder();
    if *HAS_ROOTS.get_or_init(|| match reqwest::Client::builder().build() {
        Ok(_) => true,
        Err(e) => {
            tracing::warn!(
                "HTTPS will not work: {e:?}. Install the system's certificates \
                 (package ca-certificates on most distributions)"
            );
            false
        }
    }) {
        builder
    } else {
        builder.tls_certs_only([])
    }
}

/// Use this instead of `reqwest::Client::new()`.
pub fn client() -> reqwest::Client {
    client_builder()
        .build()
        .expect("Failed to create HTTP client")
}
