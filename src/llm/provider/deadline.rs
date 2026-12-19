//! Deadlines for the built-in HTTP providers (review item E-05).
//!
//! A client-wide `reqwest` timeout also counts the time spent reading a
//! streamed body, so any reply that took longer than the limit was cut off
//! however steadily it was arriving. These helpers keep a deadline per phase
//! instead:
//!
//! - a non-streaming request keeps a total deadline ([`bounded`]);
//! - a streaming request must send its response headers within a deadline
//!   ([`send_streaming`]), then may last as long as data keeps arriving: it
//!   fails only after a silence longer than the idle limit ([`idle_bytes`]).
//!
//! A stalled reply therefore fails exactly as before; an active one is no
//! longer interrupted.

use super::error::{ProviderError, Result};
use bytes::Bytes;
use futures::{Stream, StreamExt as _};
use std::time::Duration;

/// Total deadline of a non-streaming request.
pub fn bounded(request: reqwest::RequestBuilder, total: Duration) -> reqwest::RequestBuilder {
    request.timeout(total)
}

/// Send a streaming request; the response headers must arrive within
/// `headers`. Fails with [`ProviderError::Timeout`], which the retry policy of
/// the caller treats like any other timeout.
pub async fn send_streaming(
    request: reqwest::RequestBuilder,
    headers: Duration,
) -> Result<reqwest::Response> {
    match tokio::time::timeout(headers, request.send()).await {
        Ok(response) => Ok(response?),
        Err(_) => Err(ProviderError::Timeout(headers.as_secs())),
    }
}

/// The body of `response` as a stream of chunks that fails with
/// [`ProviderError::Timeout`] when no bytes arrive for `idle`, and ends after
/// the first error. Transport errors become [`ProviderError::StreamError`].
/// Dropping the stream drops the response, which closes the connection.
pub fn idle_bytes(
    response: reqwest::Response,
    idle: Duration,
) -> impl Stream<Item = Result<Bytes>> + Send + 'static {
    let body = Box::pin(response.bytes_stream());
    futures::stream::unfold(Some(body), move |body| async move {
        let mut body = body?;
        match tokio::time::timeout(idle, body.next()).await {
            Err(_) => Some((Err(ProviderError::Timeout(idle.as_secs())), None)),
            Ok(None) => None,
            Ok(Some(Ok(chunk))) => Some((Ok(chunk), Some(body))),
            Ok(Some(Err(e))) => Some((Err(ProviderError::StreamError(e.to_string())), None)),
        }
    })
}

/// Read the whole body of a streaming response, under the idle limit.
pub async fn collect_body(response: reqwest::Response, idle: Duration) -> Result<Vec<u8>> {
    let mut body = Box::pin(idle_bytes(response, idle));
    let mut bytes = Vec::new();
    while let Some(chunk) = body.next().await {
        bytes.extend_from_slice(&chunk?);
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    /// A server that sends headers, then `chunks` with `gap` between them.
    async fn drip(chunks: usize, gap: Duration) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut buf = [0u8; 4096];
            let _ = socket.read(&mut buf).await;
            let _ = socket
                .write_all(
                    b"HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\ntransfer-encoding: chunked\r\n\r\n",
                )
                .await;
            for _ in 0..chunks {
                tokio::time::sleep(gap).await;
                if socket.write_all(b"2\r\nok\r\n").await.is_err() {
                    return;
                }
            }
            let _ = socket.write_all(b"0\r\n\r\n").await;
        });
        format!("http://{addr}/")
    }

    /// A reply that keeps arriving outlives every individual limit: total
    /// time is ~6 x 60 ms, far above the 150 ms idle limit.
    #[tokio::test]
    async fn an_active_stream_is_not_cut() {
        let url = drip(6, Duration::from_millis(60)).await;
        let client = reqwest::Client::new();
        let response = send_streaming(client.get(&url), Duration::from_secs(2))
            .await
            .unwrap();
        let body = collect_body(response, Duration::from_millis(150))
            .await
            .unwrap();
        assert_eq!(body, b"okokokokokok");
    }

    #[tokio::test]
    async fn a_silent_stream_times_out() {
        let url = drip(2, Duration::from_millis(400)).await;
        let client = reqwest::Client::new();
        let response = send_streaming(client.get(&url), Duration::from_secs(2))
            .await
            .unwrap();
        let err = collect_body(response, Duration::from_millis(100))
            .await
            .unwrap_err();
        assert!(matches!(err, ProviderError::Timeout(_)), "{err:?}");
    }

    #[tokio::test]
    async fn missing_headers_time_out() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let (_socket, _) = listener.accept().await.unwrap();
            tokio::time::sleep(Duration::from_secs(5)).await;
        });
        let client = reqwest::Client::new();
        let err = send_streaming(
            client.get(format!("http://{addr}/")),
            Duration::from_millis(100),
        )
        .await
        .unwrap_err();
        assert!(matches!(err, ProviderError::Timeout(_)), "{err:?}");
    }
}
