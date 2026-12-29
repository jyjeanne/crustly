//! HTTP clients when the system's root certificates disappear. Alone in its
//! file: it changes the environment of the process.
#![cfg(target_os = "linux")]

use crustly::utils::http;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

/// Regression: a client made after the certificates became unreadable aborted
/// Crustly, even for a local server.
#[tokio::test]
async fn plain_http_works_once_the_certificates_are_gone() {
    http::client().expect("a client before");
    std::env::set_var("SSL_CERT_FILE", "/dev/null");
    std::env::set_var("SSL_CERT_DIR", "/nonexistent");
    assert!(
        reqwest::Client::builder().build().is_err(),
        "the certificates must be gone for this test to mean anything"
    );

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        let _ = stream.read(&mut [0; 4096]).await;
        let answer = b"HTTP/1.1 200 OK\r\ncontent-length: 2\r\nconnection: close\r\n\r\nok";
        stream.write_all(answer).await.unwrap();
    });
    let client = http::build(|b| b.no_proxy()).expect("a client after");
    let url = format!("http://{address}/");
    let text = client.get(url).send().await.unwrap().text().await.unwrap();
    assert_eq!(text, "ok");
}
