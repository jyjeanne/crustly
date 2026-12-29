//! The HTTP client every request of Crustly starts from.

use reqwest::{Client, ClientBuilder};

/// Use this instead of `reqwest::Client::builder()`: `configure` gets the
/// builder, and may be called twice.
///
/// rustls reads the system's root certificates each time a client is made, and
/// refuses to make one without any: in a minimal container, or when the files
/// cannot be read at that moment. A model server on this machine, reached over
/// plain HTTP, needs none. So the client then trusts no certificate: HTTP works
/// and HTTPS fails when it connects.
pub fn build(configure: impl Fn(ClientBuilder) -> ClientBuilder) -> reqwest::Result<Client> {
    configure(Client::builder()).build().or_else(|error| {
        // Reads no file. A mistake in `configure` fails here again.
        let client = configure(Client::builder().tls_certs_only([])).build()?;
        tracing::warn!(
            "HTTPS will not work with this client: {error:?}. If the system has no \
             certificates, install them (package ca-certificates on most distributions)"
        );
        Ok(client)
    })
}

/// Use this instead of `reqwest::Client::new()`, which panics on failure.
pub fn client() -> reqwest::Result<Client> {
    build(|builder| builder)
}
