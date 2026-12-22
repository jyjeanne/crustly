//! Deterministic protocol tests for named OpenAI-compatible instances (a
//! local Strata server, for example), against a scripted mock HTTP server.
//! No GPU and no real runtime: the fixtures follow the OpenAI Chat
//! Completions contract and are not claims about a given Strata release.
//!
//! Test names start with the acceptance criterion of the Strata
//! integration spec they cover (see docs/development/STRATA_SPEC_V1.5_REVIEW.md).

use crustly::config::Config;
use crustly::llm::provider::openai_compatible::{
    self as oc, AuthState, DoctorTarget, Health, HostCheck, HttpTimeouts, InferenceState,
    Reachability,
};
use crustly::llm::provider::{
    create_named_provider, create_provider, ContentBlock, ContentDelta, ErrorCategory, LLMRequest,
    Message, OpenAIProvider, Provider, ProviderError, StreamEvent, Tool,
};
use futures::StreamExt;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

// ── Mock server ──────────────────────────────────────────────────────────────

#[derive(Clone)]
enum Step {
    Write(Vec<u8>),
    Sleep(u64),
    /// Keep the connection open until the client closes it.
    HoldUntilClosed,
}

#[derive(Clone)]
struct Reply {
    status: u16,
    headers: Vec<(String, String)>,
    /// Wait before sending the status line, in milliseconds.
    delay_head_ms: u64,
    steps: Vec<Step>,
}

impl Reply {
    fn json(status: u16, body: serde_json::Value) -> Self {
        Self {
            status,
            headers: vec![("content-type".into(), "application/json".into())],
            delay_head_ms: 0,
            steps: vec![Step::Write(body.to_string().into_bytes())],
        }
    }

    fn sse(steps: Vec<Step>) -> Self {
        Self {
            status: 200,
            headers: vec![("content-type".into(), "text/event-stream".into())],
            delay_head_ms: 0,
            steps,
        }
    }

    fn header(mut self, name: &str, value: &str) -> Self {
        self.headers.push((name.into(), value.into()));
        self
    }
}

#[derive(Clone, Debug)]
struct Recorded {
    path: String,
    headers: String,
    body: String,
}

struct Server {
    base: String,
    hits: Arc<AtomicUsize>,
    requests: Arc<Mutex<Vec<Recorded>>>,
    client_closed: Arc<AtomicBool>,
}

impl Server {
    fn chat_url(&self) -> reqwest::Url {
        reqwest::Url::parse(&format!("{}/v1/chat/completions", self.base)).unwrap()
    }

    fn last(&self) -> Recorded {
        self.requests
            .lock()
            .unwrap()
            .last()
            .cloned()
            .expect("a request")
    }

    fn hits(&self) -> usize {
        self.hits.load(Ordering::SeqCst)
    }
}

type Handler = Arc<dyn Fn(&str) -> Reply + Send + Sync>;

async fn serve(handler: impl Fn(&str) -> Reply + Send + Sync + 'static) -> Server {
    let handler: Handler = Arc::new(handler);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let hits = Arc::new(AtomicUsize::new(0));
    let requests = Arc::new(Mutex::new(Vec::new()));
    let client_closed = Arc::new(AtomicBool::new(false));
    let (h, r, c) = (hits.clone(), requests.clone(), client_closed.clone());
    tokio::spawn(async move {
        loop {
            let Ok((mut socket, _)) = listener.accept().await else {
                return;
            };
            let (handler, hits, requests, closed) =
                (handler.clone(), h.clone(), r.clone(), c.clone());
            tokio::spawn(async move {
                let Some(recorded) = read_request(&mut socket).await else {
                    return;
                };
                hits.fetch_add(1, Ordering::SeqCst);
                let reply = handler(&recorded.path);
                requests.lock().unwrap().push(recorded);
                tokio::time::sleep(Duration::from_millis(reply.delay_head_ms)).await;
                let mut head = format!("HTTP/1.1 {} X\r\nconnection: close\r\n", reply.status);
                for (name, value) in &reply.headers {
                    head.push_str(&format!("{name}: {value}\r\n"));
                }
                head.push_str("\r\n");
                if socket.write_all(head.as_bytes()).await.is_err() {
                    return;
                }
                for step in reply.steps {
                    match step {
                        Step::Write(bytes) => {
                            if socket.write_all(&bytes).await.is_err() {
                                closed.store(true, Ordering::SeqCst);
                                return;
                            }
                            let _ = socket.flush().await;
                        }
                        Step::Sleep(ms) => tokio::time::sleep(Duration::from_millis(ms)).await,
                        Step::HoldUntilClosed => {
                            let mut buf = [0u8; 64];
                            loop {
                                match tokio::time::timeout(
                                    Duration::from_secs(10),
                                    socket.read(&mut buf),
                                )
                                .await
                                {
                                    Ok(Ok(0)) | Ok(Err(_)) => {
                                        closed.store(true, Ordering::SeqCst);
                                        return;
                                    }
                                    Ok(Ok(_)) => {}
                                    Err(_) => return,
                                }
                            }
                        }
                    }
                }
                let _ = socket.shutdown().await;
            });
        }
    });
    Server {
        base: format!("http://{addr}"),
        hits,
        requests,
        client_closed,
    }
}

async fn read_request(socket: &mut tokio::net::TcpStream) -> Option<Recorded> {
    let mut data = Vec::new();
    let mut buf = [0u8; 8192];
    loop {
        let n = socket.read(&mut buf).await.ok()?;
        if n == 0 {
            return None;
        }
        data.extend_from_slice(&buf[..n]);
        let Some(end) = data.windows(4).position(|w| w == b"\r\n\r\n") else {
            continue;
        };
        let head = String::from_utf8_lossy(&data[..end]).to_string();
        let length = head
            .lines()
            .find_map(|l| {
                let (k, v) = l.split_once(':')?;
                k.eq_ignore_ascii_case("content-length")
                    .then(|| v.trim().parse::<usize>().ok())?
            })
            .unwrap_or(0);
        while data.len() < end + 4 + length {
            let n = socket.read(&mut buf).await.ok()?;
            if n == 0 {
                break;
            }
            data.extend_from_slice(&buf[..n]);
        }
        let path = head
            .lines()
            .next()
            .and_then(|l| l.split_whitespace().nth(1))
            .unwrap_or("/")
            .to_string();
        let body = String::from_utf8_lossy(&data[end + 4..]).to_string();
        return Some(Recorded {
            path,
            headers: head,
            body,
        });
    }
}

// ── Fixtures ─────────────────────────────────────────────────────────────────

fn timeouts(idle_ms: u64, headers_ms: u64) -> HttpTimeouts {
    HttpTimeouts {
        connect: Duration::from_secs(2),
        response_headers: Duration::from_millis(headers_ms),
        stream_idle: Duration::from_millis(idle_ms),
        request: None,
    }
}

fn instance(server: &Server, key: Option<&str>) -> OpenAIProvider {
    instance_with(server, key, timeouts(2_000, 2_000), None)
}

fn instance_with(
    server: &Server,
    key: Option<&str>,
    t: HttpTimeouts,
    context: Option<u32>,
) -> OpenAIProvider {
    OpenAIProvider::compatible(
        "strata",
        server.chat_url(),
        key.map(str::to_string),
        "strata".to_string(),
        t,
        true,
        context,
    )
}

fn request() -> LLMRequest {
    LLMRequest::new("strata", vec![Message::user("hello")]).with_max_tokens(64)
}

fn tool(name: &str) -> Tool {
    Tool {
        name: name.to_string(),
        description: "test tool".to_string(),
        input_schema: serde_json::json!({
            "type": "object",
            "properties": {"path": {"type": "string"}},
            "required": ["path"]
        }),
    }
}

fn data(value: serde_json::Value) -> Step {
    Step::Write(format!("data: {value}\n\n").into_bytes())
}

fn text_chunk(text: &str) -> serde_json::Value {
    serde_json::json!({"id": "c1", "choices": [{"index": 0, "delta": {"content": text}}]})
}

fn finish_chunk(reason: &str) -> serde_json::Value {
    serde_json::json!({"id": "c1", "choices": [{"index": 0, "delta": {}, "finish_reason": reason}]})
}

fn done() -> Step {
    Step::Write(b"data: [DONE]\n\n".to_vec())
}

fn completion(content: serde_json::Value) -> serde_json::Value {
    serde_json::json!({
        "id": "r1",
        "model": "loaded-model",
        "choices": [{"index": 0, "message": content, "finish_reason": "stop"}],
        "usage": {"prompt_tokens": 5, "completion_tokens": 2},
        // Fields the provider does not consume are ignored.
        "timings": {"predicted_per_second": 42.0},
        "strata_rejected_tool_calls": []
    })
}

/// Drain a stream into (events, first error).
async fn collect(
    provider: &OpenAIProvider,
    req: LLMRequest,
) -> (Vec<StreamEvent>, Option<ProviderError>) {
    let mut events = Vec::new();
    let mut stream = match provider.stream(req).await {
        Ok(s) => s,
        Err(e) => return (events, Some(e)),
    };
    while let Some(item) = stream.next().await {
        match item {
            Ok(e) => events.push(e),
            Err(e) => return (events, Some(e)),
        }
    }
    (events, None)
}

fn text_of(events: &[StreamEvent]) -> String {
    events
        .iter()
        .filter_map(|e| match e {
            StreamEvent::ContentBlockDelta {
                delta: ContentDelta::TextDelta { text },
                ..
            } => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

fn thinking_of(events: &[StreamEvent]) -> String {
    events
        .iter()
        .filter_map(|e| match e {
            StreamEvent::ContentBlockDelta {
                delta: ContentDelta::ThinkingDelta { thinking },
                ..
            } => Some(thinking.as_str()),
            _ => None,
        })
        .collect()
}

fn tool_uses(events: &[StreamEvent]) -> Vec<(String, String, serde_json::Value)> {
    events
        .iter()
        .filter_map(|e| match e {
            StreamEvent::ContentBlockStart {
                content_block: ContentBlock::ToolUse { id, name, input },
                ..
            } => Some((id.clone(), name.clone(), input.clone())),
            _ => None,
        })
        .collect()
}

// ── Requests ─────────────────────────────────────────────────────────────────

/// AC-04: the bearer header is sent only when a key is configured.
#[tokio::test]
async fn ac04_bearer_header_only_with_a_key() {
    let server = serve(|_| {
        Reply::json(
            200,
            completion(serde_json::json!({"role": "assistant", "content": "ok"})),
        )
    })
    .await;

    instance(&server, None).complete(request()).await.unwrap();
    assert!(!server
        .last()
        .headers
        .to_ascii_lowercase()
        .contains("authorization"));

    let key = format!("{}-{}", "local", "secret-1234");
    instance(&server, Some(&key))
        .complete(request())
        .await
        .unwrap();
    let headers = server.last().headers;
    assert!(headers.contains(&format!("Bearer {key}")), "{headers}");
}

/// AC-14 / UT-04: no `strata_*` field, and no `response_format` with tools.
#[tokio::test]
async fn ac14_request_carries_no_strata_fields() {
    let server = serve(|_| {
        Reply::json(
            200,
            completion(serde_json::json!({"role": "assistant", "content": "ok"})),
        )
    })
    .await;
    let req = request()
        .with_tools(vec![tool("read_file")])
        .with_response_format(serde_json::json!({"type": "json_object"}));
    instance(&server, None).complete(req).await.unwrap();

    let body: serde_json::Value = serde_json::from_str(&server.last().body).unwrap();
    fn keys(v: &serde_json::Value, out: &mut Vec<String>) {
        match v {
            serde_json::Value::Object(map) => {
                for (k, v) in map {
                    out.push(k.clone());
                    keys(v, out);
                }
            }
            serde_json::Value::Array(items) => items.iter().for_each(|i| keys(i, out)),
            _ => {}
        }
    }
    let mut all = Vec::new();
    keys(&body, &mut all);
    assert!(all.iter().all(|k| !k.starts_with("strata")), "{all:?}");
    assert!(body.get("response_format").is_none());
    assert_eq!(body["model"], "strata");
    assert_eq!(body["max_tokens"], 64);
    assert!(body["tools"].is_array());
}

/// UT-05: a non-streaming reply with unknown fields; reasoning is kept apart.
#[tokio::test]
async fn ut05_non_streaming_reply_with_unknown_fields() {
    let server = serve(|_| {
        Reply::json(
            200,
            completion(serde_json::json!({
                "role": "assistant",
                "content": "the answer",
                "reasoning_content": "thinking..."
            })),
        )
    })
    .await;
    let response = instance(&server, None).complete(request()).await.unwrap();
    assert!(
        matches!(&response.content[0], ContentBlock::Thinking { thinking } if thinking == "thinking...")
    );
    assert!(matches!(&response.content[1], ContentBlock::Text { text } if text == "the answer"));
    assert_eq!(response.usage.input_tokens, 5);
}

/// AC-01: the legacy `[providers.openai] base_url` in the README's `/v1`
/// form reaches `/v1/chat/completions`, and a configured key is sent.
#[tokio::test]
async fn ac01_legacy_v1_base_url_reaches_chat_completions_with_its_key() {
    let server = serve(|_| {
        Reply::json(
            200,
            completion(serde_json::json!({"role": "assistant", "content": "ok"})),
        )
    })
    .await;
    let key = format!("{}-{}", "remote", "key-5678");
    let config: Config = toml::from_str(&format!(
        "[providers.openai]\nbase_url = \"{}/v1\"\napi_key = \"{key}\"\n",
        server.base
    ))
    .unwrap();
    let provider = create_provider(&config).unwrap();
    assert_eq!(provider.name(), "openai");
    provider.complete(request()).await.unwrap();
    let last = server.last();
    assert_eq!(last.path, "/v1/chat/completions");
    assert!(last.headers.contains(&format!("Bearer {key}")));
}

// ── Configuration ────────────────────────────────────────────────────────────

/// AC-03: adding an instance leaves a cloud `[providers.openai]` usable and
/// unchanged; `primary` picks either.
#[test]
fn ac03_instance_does_not_displace_cloud_openai() {
    let cloud_key = format!("{}-{}", "cloud", "key-0000");
    let base = format!("[providers.openai]\napi_key = \"{cloud_key}\"\n");
    let with_instance = format!(
        "{base}\n[providers.openai_compatible.strata]\nendpoint = \"http://127.0.0.1:8080\"\ndiscover = false\n"
    );

    let only_cloud: Config = toml::from_str(&base).unwrap();
    assert_eq!(create_provider(&only_cloud).unwrap().name(), "openai");

    let both: Config = toml::from_str(&with_instance).unwrap();
    both.validate().unwrap();
    let main = create_provider(&both).unwrap();
    assert_eq!(main.name(), "strata");
    assert!(main.is_local());
    let cloud = create_named_provider(&both, "openai").unwrap();
    assert_eq!(cloud.name(), "openai");
    assert!(!cloud.is_local());
    assert_eq!(
        create_named_provider(&both, "strata").unwrap().name(),
        "strata"
    );
    assert_eq!(
        create_named_provider(&both, "openai_compatible.strata")
            .unwrap()
            .name(),
        "strata"
    );

    let primary_cloud: Config = toml::from_str(&format!(
        "[providers]\nprimary = \"openai\"\n{with_instance}"
    ))
    .unwrap();
    assert_eq!(create_provider(&primary_cloud).unwrap().name(), "openai");

    let mut overridden: Config = toml::from_str(&with_instance).unwrap();
    assert_eq!(
        overridden
            .providers
            .override_default_model("qwen")
            .as_deref(),
        Some("strata")
    );
    assert_eq!(
        create_provider(&overridden).unwrap().default_model(),
        "qwen"
    );

    // `primary` spelled as `create_named_provider` accepts it: `--model`
    // reaches the instance it selects, not another provider.
    let mut prefixed: Config = toml::from_str(&format!(
        "[providers]\nprimary = \"openai_compatible.strata\"\n{with_instance}"
    ))
    .unwrap();
    assert_eq!(
        prefixed.providers.override_default_model("qwen").as_deref(),
        Some("strata")
    );
    assert_eq!(create_provider(&prefixed).unwrap().default_model(), "qwen");
}

#[test]
fn invalid_instance_configuration_is_refused() {
    let bad: Config = toml::from_str(
        "[providers.openai_compatible.strata]\nendpoint = \"http://u:p@127.0.0.1:8080\"\n",
    )
    .unwrap();
    assert!(bad.validate().is_err());
    let reserved: Config = toml::from_str(
        "[providers.openai_compatible.openai]\nendpoint = \"http://127.0.0.1:8080\"\n",
    )
    .unwrap();
    assert!(reserved.validate().is_err());
    let disabled: Config = toml::from_str(
        "[providers.openai_compatible.strata]\nenabled = false\nendpoint = \"http://127.0.0.1:8080\"\n",
    )
    .unwrap();
    assert!(create_named_provider(&disabled, "strata").is_err());
}

/// AC-16: the context window comes from configuration, else discovery; a
/// configured value larger than the reported one is clamped.
#[tokio::test]
async fn ac16_context_window_discovery_and_clamping() {
    let server = serve(|path| match path {
        "/props" => Reply::json(
            200,
            serde_json::json!({"default_generation_settings": {"n_ctx": 16384}}),
        ),
        _ => Reply::json(404, serde_json::json!({"error": "not found"})),
    })
    .await;

    let unconfigured = instance_with(&server, None, timeouts(2_000, 2_000), None);
    assert_eq!(
        unconfigured.context_window("strata"),
        Some(oc::DEFAULT_LOCAL_CONTEXT_WINDOW)
    );
    unconfigured.spawn_context_discovery();
    let configured = instance_with(&server, None, timeouts(2_000, 2_000), Some(65_536));
    configured.spawn_context_discovery();

    let deadline = Instant::now() + Duration::from_secs(5);
    while unconfigured.context_window("strata") != Some(16_384) && Instant::now() < deadline {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert_eq!(unconfigured.context_window("strata"), Some(16_384));
    while configured.context_window("strata") != Some(16_384) && Instant::now() < deadline {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert_eq!(configured.context_window("strata"), Some(16_384));
}

/// Discovery failures never block or break inference.
#[tokio::test]
async fn discovery_failure_leaves_the_configured_window() {
    let server = serve(|path| match path {
        "/v1/chat/completions" => Reply::json(
            200,
            completion(serde_json::json!({"role": "assistant", "content": "ok"})),
        ),
        _ => Reply::json(500, serde_json::json!({"error": "boom"})),
    })
    .await;
    let provider = instance_with(&server, None, timeouts(2_000, 2_000), Some(32_768));
    provider.spawn_context_discovery();
    provider.complete(request()).await.unwrap();
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(provider.context_window("strata"), Some(32_768));
}

// ── Streaming ────────────────────────────────────────────────────────────────

/// AC-05 / §15.3: split chunks, CRLF, keep-alive comments, reasoning
/// deltas, multi-byte text split across writes, `[DONE]`.
#[tokio::test]
async fn ac05_streaming_reply_is_decoded_incrementally() {
    let crab = "data: {\"id\":\"c1\",\"choices\":[{\"index\":0,\"delta\":{\"content\":\"🦀 ok\"}}]}\r\n\r\n";
    let split = crab.find('🦀').unwrap() + 2;
    let server = serve(move |_| {
        Reply::sse(vec![
            Step::Write(b": keep-alive\n\n".to_vec()),
            data(serde_json::json!({"id": "c1", "choices": [{"index": 0, "delta": {"reasoning_content": "hmm"}}]})),
            Step::Write(crab.as_bytes()[..split].to_vec()),
            Step::Sleep(30),
            Step::Write(crab.as_bytes()[split..].to_vec()),
            data(text_chunk(" two")),
            data(finish_chunk("stop")),
            done(),
        ])
        .header("content-type", "text/event-stream; charset=utf-8")
    })
    .await;
    let (events, error) = collect(&instance(&server, None), request()).await;
    assert!(error.is_none(), "{error:?}");
    assert_eq!(text_of(&events), "🦀 ok two");
    assert_eq!(thinking_of(&events), "hmm");
    assert!(matches!(events.last(), Some(StreamEvent::MessageStop)));
    let body: serde_json::Value = serde_json::from_str(&server.last().body).unwrap();
    assert_eq!(body["stream"], true);
}

/// The first text arrives before the reply is complete. The server never
/// completes it, so a provider that waited for the end would get an idle
/// timeout instead of the text: no wall-clock bound, which a slow runner
/// (coverage instrumentation) can miss.
#[tokio::test]
async fn ac05_first_text_arrives_before_completion() {
    let server =
        serve(|_| Reply::sse(vec![data(text_chunk("early")), Step::HoldUntilClosed])).await;
    let provider = instance(&server, None);
    let mut stream = provider.stream(request()).await.unwrap();
    loop {
        match stream.next().await.unwrap().unwrap() {
            StreamEvent::ContentBlockDelta {
                delta: ContentDelta::TextDelta { text },
                ..
            } => {
                assert_eq!(text, "early");
                break;
            }
            _ => continue,
        }
    }
}

/// AC-06: keep-alives during a long prompt read do not trip the idle
/// timeout; a stalled stream does.
#[tokio::test]
async fn ac06_keep_alives_reset_the_idle_timer_and_a_stall_times_out() {
    let alive = serve(|_| {
        let mut steps = Vec::new();
        for _ in 0..6 {
            steps.push(Step::Write(b": keep-alive\n\n".to_vec()));
            steps.push(Step::Sleep(150));
        }
        steps.extend([data(text_chunk("ok")), data(finish_chunk("stop")), done()]);
        Reply::sse(steps)
    })
    .await;
    let (events, error) = collect(
        &instance_with(&alive, None, timeouts(400, 2_000), None),
        request(),
    )
    .await;
    assert!(error.is_none(), "{error:?}");
    assert_eq!(text_of(&events), "ok");

    let stalled = serve(|_| Reply::sse(vec![data(text_chunk("par")), Step::Sleep(1_500)])).await;
    let (events, error) = collect(
        &instance_with(&stalled, None, timeouts(300, 2_000), None),
        request(),
    )
    .await;
    assert_eq!(text_of(&events), "par");
    assert!(
        matches!(error, Some(ProviderError::Timeout(_))),
        "{error:?}"
    );
}

/// FR-05: the response-header timeout is separate from the idle timeout.
#[tokio::test]
async fn fr05_response_header_timeout() {
    let server = serve(|_| {
        let mut reply = Reply::sse(vec![done()]);
        // Far beyond the bound below, which leaves room for a slow runner.
        reply.delay_head_ms = 60_000;
        reply
    })
    .await;
    let started = Instant::now();
    let error = instance_with(&server, None, timeouts(30_000, 300), None)
        .complete(request())
        .await
        .unwrap_err();
    assert!(matches!(error, ProviderError::Timeout(_)), "{error:?}");
    assert_eq!(error.category(), ErrorCategory::Timeout);
    assert!(started.elapsed() < Duration::from_secs(15));
}

/// AC-13: a stream that ends without `[DONE]` or a finish reason is
/// incomplete, and its tool-call fragments are not emitted.
#[tokio::test]
async fn ac13_eof_without_completion_signal_is_incomplete() {
    let server = serve(|_| {
        Reply::sse(vec![
            data(text_chunk("partial answer")),
            data(serde_json::json!({"id": "c1", "choices": [{"index": 0, "delta": {"tool_calls": [
                {"index": 0, "id": "call_1", "function": {"name": "write_file", "arguments": "{\"path\":"}}
            ]}}]})),
        ])
    })
    .await;
    let (events, error) = collect(&instance(&server, None), request()).await;
    assert_eq!(text_of(&events), "partial answer");
    assert!(tool_uses(&events).is_empty());
    assert!(!events.iter().any(|e| matches!(e, StreamEvent::MessageStop)));
    let error = error.expect("an error");
    assert_eq!(error.category(), ErrorCategory::IncompleteResponse);
    assert!(!error.is_retryable());
}

/// A finish reason followed by EOF (no `[DONE]`) is accepted (OQ-06).
#[tokio::test]
async fn eof_after_finish_reason_is_complete() {
    let server =
        serve(|_| Reply::sse(vec![data(text_chunk("ok")), data(finish_chunk("stop"))])).await;
    let (events, error) = collect(&instance(&server, None), request()).await;
    assert!(error.is_none(), "{error:?}");
    assert!(matches!(events.last(), Some(StreamEvent::MessageStop)));
}

/// §6.2 / §6.7: protocol failures are errors, never a successful reply.
#[tokio::test]
async fn protocol_errors_in_the_stream() {
    let cases: Vec<(&str, Reply)> = vec![
        (
            "invalid json",
            Reply::sse(vec![Step::Write(b"data: {not json\n\n".to_vec()), done()]),
        ),
        (
            "invalid utf-8",
            Reply::sse(vec![Step::Write(b"data: \xFF\xFE\n\n".to_vec()), done()]),
        ),
        (
            "error event",
            Reply::sse(vec![data(
                serde_json::json!({"error": {"message": "engine crashed"}}),
            )]),
        ),
        (
            "wrong content type",
            Reply {
                headers: vec![("content-type".into(), "text/html".into())],
                ..Reply::sse(vec![done()])
            },
        ),
        (
            "non-utf-8 charset",
            Reply {
                headers: vec![(
                    "content-type".into(),
                    "text/event-stream; charset=latin1".into(),
                )],
                ..Reply::sse(vec![done()])
            },
        ),
        ("empty stream", Reply::sse(vec![])),
    ];
    for (label, reply) in cases {
        let server = serve(move |_| reply.clone()).await;
        let (_, error) = collect(&instance(&server, None), request()).await;
        let error = error.unwrap_or_else(|| panic!("{label}: expected an error"));
        assert!(
            matches!(
                error.category(),
                ErrorCategory::Protocol | ErrorCategory::IncompleteResponse
            ),
            "{label}: {error:?}"
        );
    }
}

/// A missing Content-Type is accepted.
#[tokio::test]
async fn missing_content_type_is_accepted() {
    let server = serve(|_| Reply {
        headers: vec![],
        ..Reply::sse(vec![data(text_chunk("ok")), done()])
    })
    .await;
    let (events, error) = collect(&instance(&server, None), request()).await;
    assert!(error.is_none(), "{error:?}");
    assert_eq!(text_of(&events), "ok");
}

// ── Tool calls ───────────────────────────────────────────────────────────────

fn call_delta(index: usize, id: Option<&str>, name: Option<&str>, args: &str) -> Step {
    let mut function = serde_json::json!({"arguments": args});
    if let Some(name) = name {
        function["name"] = name.into();
    }
    let mut call = serde_json::json!({"index": index, "function": function});
    if let Some(id) = id {
        call["id"] = id.into();
    }
    data(
        serde_json::json!({"id": "c1", "choices": [{"index": 0, "delta": {"tool_calls": [call]}}]}),
    )
}

/// AC-07 / §15.4: fragments split across events and network chunks are
/// assembled; several calls keep their order; text and calls coexist.
#[tokio::test]
async fn ac07_tool_calls_are_assembled_from_fragments() {
    let server = serve(|_| {
        let split = call_delta(1, None, None, "\"b.rs\"}");
        let Step::Write(bytes) = split else { unreachable!() };
        Reply::sse(vec![
            data(serde_json::json!({"id": "c1", "choices": [{"index": 0, "delta": {
                "content": "reading",
                "tool_calls": [{"index": 0, "id": "call_a", "function": {"name": "read_file", "arguments": ""}}]
            }}]})),
            call_delta(0, None, None, "{\"path\":"),
            call_delta(0, None, None, "\"a.rs\"}"),
            call_delta(1, Some("call_b"), Some("read_file"), "{\"path\":"),
            Step::Write(bytes[..10].to_vec()),
            Step::Sleep(20),
            Step::Write(bytes[10..].to_vec()),
            data(finish_chunk("tool_calls")),
            done(),
        ])
    })
    .await;
    let (events, error) = collect(&instance(&server, None), request()).await;
    assert!(error.is_none(), "{error:?}");
    assert_eq!(text_of(&events), "reading");
    let calls = tool_uses(&events);
    assert_eq!(calls.len(), 2);
    assert_eq!(
        calls[0],
        (
            "call_a".into(),
            "read_file".into(),
            serde_json::json!({"path": "a.rs"})
        )
    );
    assert_eq!(
        calls[1],
        (
            "call_b".into(),
            "read_file".into(),
            serde_json::json!({"path": "b.rs"})
        )
    );
}

/// Invalid JSON arguments are not turned into `{}` (which a tool without
/// required arguments would accept): they stay text, so the agent refuses
/// the call. A call without an id gets one.
#[tokio::test]
async fn ac07_invalid_arguments_stay_invalid_and_missing_ids_are_filled() {
    let server = serve(|_| {
        Reply::sse(vec![
            call_delta(0, Some("call_a"), Some("ls"), "{oops"),
            call_delta(1, None, Some("ls"), "{}"),
            data(finish_chunk("tool_calls")),
            done(),
        ])
    })
    .await;
    let (events, error) = collect(&instance(&server, None), request()).await;
    assert!(error.is_none(), "{error:?}");
    let calls = tool_uses(&events);
    assert_eq!(calls[0].2, serde_json::Value::String("{oops".into()));
    assert_eq!(calls[1].0, "call_1");
    assert_eq!(calls[1].2, serde_json::json!({}));
}

#[tokio::test]
async fn ac07_duplicate_ids_and_nameless_calls_are_refused() {
    let duplicate = serve(|_| {
        Reply::sse(vec![
            call_delta(0, Some("same"), Some("ls"), "{}"),
            call_delta(1, Some("same"), Some("ls"), "{}"),
            data(finish_chunk("tool_calls")),
            done(),
        ])
    })
    .await;
    let (events, error) = collect(&instance(&duplicate, None), request()).await;
    assert!(tool_uses(&events).is_empty());
    assert_eq!(error.unwrap().category(), ErrorCategory::Protocol);

    let nameless = serve(|_| {
        Reply::sse(vec![
            call_delta(0, Some("call_a"), None, "{}"),
            data(finish_chunk("tool_calls")),
            done(),
        ])
    })
    .await;
    let (events, error) = collect(&instance(&nameless, None), request()).await;
    assert!(tool_uses(&events).is_empty());
    assert!(error.is_some());
}

/// §7.4: an undeclared call returned as text (with
/// `strata_rejected_tool_calls`) stays text; nothing is executed.
#[tokio::test]
async fn rejected_tool_calls_returned_as_text_stay_text() {
    let server = serve(|_| {
        Reply::sse(vec![
            data(text_chunk("{\"name\": \"rm_rf\", \"arguments\": {}}")),
            data(serde_json::json!({"id": "c1", "choices": [{"index": 0, "delta": {}, "finish_reason": "stop"}],
                "strata_rejected_tool_calls": [{"name": "rm_rf"}]})),
            done(),
        ])
    })
    .await;
    let (events, error) = collect(&instance(&server, None), request()).await;
    assert!(error.is_none());
    assert!(tool_uses(&events).is_empty());
    assert!(text_of(&events).contains("rm_rf"));
}

/// Non-streaming: duplicate ids are a protocol error.
#[tokio::test]
async fn non_streaming_duplicate_tool_call_ids_are_refused() {
    let server = serve(|_| {
        Reply::json(
            200,
            completion(
                serde_json::json!({"role": "assistant", "content": null, "tool_calls": [
                    {"id": "x", "type": "function", "function": {"name": "ls", "arguments": "{}"}},
                    {"id": "x", "type": "function", "function": {"name": "ls", "arguments": "{}"}}
                ]}),
            ),
        )
    })
    .await;
    let error = instance(&server, None)
        .complete(request())
        .await
        .unwrap_err();
    assert_eq!(error.category(), ErrorCategory::Protocol);
}

// ── Errors and retries ───────────────────────────────────────────────────────

/// AC-10 / AC-12: each status maps to its category, the server message is
/// kept without the key, and no request is retried.
#[tokio::test]
async fn ac10_ac12_status_mapping_without_retry() {
    let key = format!("{}-{}", "secret", "key-9876");
    let leaked = key.clone();
    let cases: Vec<(u16, serde_json::Value, Option<&str>, ErrorCategory)> = vec![
        (
            400,
            serde_json::json!({"error": {"message": "bad field"}}),
            None,
            ErrorCategory::Request,
        ),
        (
            400,
            serde_json::json!({"error": {"message": "the request exceeds the available context size"}}),
            None,
            ErrorCategory::Context,
        ),
        (
            401,
            serde_json::json!({"error": {"message": format!("invalid key {leaked}")}}),
            None,
            ErrorCategory::Authentication,
        ),
        (
            403,
            serde_json::json!({"error": {"message": "Host 'pc' is not allowed (allowed_hosts)"}}),
            None,
            ErrorCategory::HostNotAllowed,
        ),
        (
            403,
            serde_json::json!({"error": {"message": "forbidden"}}),
            None,
            ErrorCategory::Authentication,
        ),
        (
            404,
            serde_json::json!({"error": "no route"}),
            None,
            ErrorCategory::Request,
        ),
        (
            413,
            serde_json::json!({"error": "too large"}),
            None,
            ErrorCategory::Context,
        ),
        (
            429,
            serde_json::json!({"error": {"message": "slow down"}}),
            Some("7"),
            ErrorCategory::RateLimited,
        ),
        (
            500,
            serde_json::json!({"error": {"message": "engine failed"}}),
            None,
            ErrorCategory::RuntimeError,
        ),
        (
            502,
            serde_json::json!({"error": {"message": "schema", "type": "structured_output_failed"}}),
            None,
            ErrorCategory::RuntimeError,
        ),
        (
            503,
            serde_json::json!({"error": {"message": "the GPU is in use by another program"}}),
            Some("30"),
            ErrorCategory::RuntimeBusy,
        ),
    ];
    for (status, body, retry_after, category) in cases {
        let server = serve(move |_| {
            let reply = Reply::json(status, body.clone());
            match retry_after {
                Some(secs) => reply.header("retry-after", secs),
                None => reply,
            }
        })
        .await;
        let provider = instance(&server, Some(&key));
        for streaming in [false, true] {
            let error = if streaming {
                collect(&provider, request()).await.1.expect("an error")
            } else {
                provider.complete(request()).await.unwrap_err()
            };
            assert_eq!(
                error.category(),
                category,
                "{status} streaming={streaming}: {error}"
            );
            assert!(!error.to_string().contains(&key), "{error}");
        }
        assert_eq!(server.hits(), 2, "status {status}: no retry");
        if status == 503 {
            let error = provider.complete(request()).await.unwrap_err();
            assert!(error.to_string().contains("GPU is in use"), "{error}");
            assert!(error.to_string().contains("30 s"), "{error}");
        }
        if status == 403 && category == ErrorCategory::HostNotAllowed {
            let error = provider.complete(request()).await.unwrap_err();
            assert!(error.to_string().contains("allowed hosts"), "{error}");
        }
    }
}

/// A refused connection is a connection error, not retried.
#[tokio::test]
async fn connection_refused_is_not_retried() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    drop(listener);
    let url = reqwest::Url::parse(&format!("http://127.0.0.1:{port}/v1/chat/completions")).unwrap();
    // How long one refused attempt takes here: immediate on Linux and
    // macOS, about 2 s on Windows, which retries the SYN before reporting
    // the refusal. The header deadline (it covers connecting) must outlast
    // it, or the error would be a timeout.
    let probe = Instant::now();
    assert!(tokio::net::TcpStream::connect(("127.0.0.1", port))
        .await
        .is_err());
    let one_attempt = probe.elapsed();
    let provider = OpenAIProvider::compatible(
        "strata",
        url,
        None,
        "strata".into(),
        HttpTimeouts {
            connect: Duration::from_secs(30),
            ..timeouts(1_000, 30_000)
        },
        true,
        None,
    );
    let started = Instant::now();
    let error = provider.complete(request()).await.unwrap_err();
    assert_eq!(error.category(), ErrorCategory::Connection, "{error}");
    // One attempt only: the default retry policy would make three, with
    // 100 + 200 + 400 ms of backoff between them.
    let elapsed = started.elapsed();
    assert!(
        elapsed < one_attempt * 2 + Duration::from_millis(300),
        "{elapsed:?} for one attempt of {one_attempt:?}: was it retried?"
    );
}

/// The legacy provider keeps its retries (no change for cloud OpenAI).
#[tokio::test]
async fn legacy_provider_still_retries_server_errors() {
    let server = serve(|_| Reply::json(500, serde_json::json!({"error": {"message": "x"}}))).await;
    let provider = OpenAIProvider::local(format!("{}/v1/chat/completions", server.base));
    assert!(provider.complete(request()).await.is_err());
    assert_eq!(server.hits(), 4);
}

/// Redirects are not followed, so the key never reaches another origin.
#[tokio::test]
async fn redirects_are_not_followed() {
    let other = serve(|_| {
        Reply::json(
            200,
            completion(serde_json::json!({"role": "assistant", "content": "ok"})),
        )
    })
    .await;
    let target = format!("{}/v1/chat/completions", other.base);
    let server =
        serve(move |_| Reply::json(307, serde_json::json!({})).header("location", &target)).await;
    let key = format!("{}-{}", "redirect", "key-1111");
    assert!(instance(&server, Some(&key))
        .complete(request())
        .await
        .is_err());
    assert_eq!(other.hits(), 0);
}

// ── Cancellation ─────────────────────────────────────────────────────────────

/// AC-11 (mock part): dropping the stream closes the connection promptly;
/// the next request succeeds.
#[tokio::test]
async fn ac11_dropping_the_stream_closes_the_connection() {
    let calls = Arc::new(AtomicUsize::new(0));
    let c = calls.clone();
    let server = serve(move |_| {
        if c.fetch_add(1, Ordering::SeqCst) == 0 {
            Reply::sse(vec![data(text_chunk("working")), Step::HoldUntilClosed])
        } else {
            Reply::sse(vec![
                data(text_chunk("next")),
                data(finish_chunk("stop")),
                done(),
            ])
        }
    })
    .await;
    let provider = instance(&server, None);
    let mut stream = provider.stream(request()).await.unwrap();
    while let Some(Ok(event)) = stream.next().await {
        if matches!(event, StreamEvent::ContentBlockDelta { .. }) {
            break;
        }
    }
    let cancelled_at = Instant::now();
    drop(stream);
    while !server.client_closed.load(Ordering::SeqCst)
        && cancelled_at.elapsed() < Duration::from_secs(2)
    {
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert!(server.client_closed.load(Ordering::SeqCst));
    assert!(cancelled_at.elapsed() < Duration::from_secs(1));

    let (events, error) = collect(&provider, request()).await;
    assert!(error.is_none());
    assert_eq!(text_of(&events), "next");
}

// ── Diagnostic ───────────────────────────────────────────────────────────────

fn target(server_base: &str, key: Option<&str>) -> DoctorTarget {
    DoctorTarget {
        name: "strata".into(),
        endpoint: oc::normalize_chat_endpoint(server_base).unwrap(),
        api_key: key.map(str::to_string),
        key_source: key.map(|_| oc::KeySource::Environment),
        label: "strata".into(),
        configured_context: None,
        timeouts: timeouts(2_000, 2_000),
    }
}

/// AC-17: the diagnostic for a running, a stopped, a wrong-key and a
/// Host-rejecting server.
#[tokio::test]
async fn ac17_connection_diagnostic() {
    let running = serve(|path| match path {
        "/v1/models" => Reply::json(
            200,
            serde_json::json!({"data": [{"id": "qwen-pack", "meta": {"n_ctx": 32768}}]}),
        ),
        "/health" => Reply::json(200, serde_json::json!({"status": "ok"})),
        _ => Reply::json(
            200,
            completion(serde_json::json!({"role": "assistant", "content": "OK"})),
        ),
    })
    .await;
    let d = oc::diagnose(&target(&running.base, None), true).await;
    assert_eq!(d.reachability, Reachability::Reachable);
    assert_eq!(d.auth, AuthState::NotRequired);
    assert_eq!(d.host_check, HostCheck::Accepted);
    assert_eq!(d.health, Health::Healthy);
    assert_eq!(
        d.model.as_ref().and_then(|m| m.id.as_deref()),
        Some("qwen-pack")
    );
    assert_eq!(d.context, Some(32_768));
    assert_eq!(d.inference, InferenceState::Successful);
    assert!(d.is_ok());
    let text = d.to_string();
    assert!(text.contains("Loaded model:    qwen-pack"), "{text}");
    assert!(!running
        .requests
        .lock()
        .unwrap()
        .iter()
        .any(|r| r.path == "/load" || r.path == "/unload"));

    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let stopped = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
    drop(listener);
    let d = oc::diagnose(&target(&stopped, None), true).await;
    assert!(matches!(d.reachability, Reachability::Unreachable(_)));
    assert_eq!(d.inference, InferenceState::NotExecuted);
    assert!(!d.is_ok());

    let key = format!("{}-{}", "wrong", "key-2222");
    let wrong_key = serve(|_| {
        Reply::json(
            401,
            serde_json::json!({"error": {"message": "invalid api key"}}),
        )
    })
    .await;
    let d = oc::diagnose(&target(&wrong_key.base, Some(&key)), false).await;
    assert_eq!(d.auth, AuthState::Failed(401));
    assert!(!d.to_string().contains(&key));
    assert!(!d.is_ok());

    let host = serve(|_| Reply::json(403, serde_json::json!({"error": {"message": "Host 'my-pc' is not allowed; set allowed_hosts"}}))).await;
    let d = oc::diagnose(&target(&host.base, None), false).await;
    assert!(matches!(d.host_check, HostCheck::Rejected(_)));
    assert!(!d.is_ok());

    let unloaded = serve(|path| match path {
        "/v1/models" => Reply::json(
            200,
            serde_json::json!({"data": [{"id": "qwen-pack", "status": "unloaded"}]}),
        ),
        _ => Reply::json(404, serde_json::json!({})),
    })
    .await;
    let d = oc::diagnose(&target(&unloaded.base, None), false).await;
    assert!(d.to_string().contains("qwen-pack (unloaded)"));
    // Not asked while the model is unloaded (OQ-16).
    assert!(matches!(d.health, Health::NotChecked(_)));
}

/// ADR 0008: the diagnostic names where the key came from and never prints
/// it, even when the server echoes it back in an error.
#[tokio::test]
async fn doctor_output_never_contains_the_key() {
    let key = format!("{}-{}", "echoed", "key-9876543210abcdef");
    let echoed = key.clone();
    let server = serve(move |path| match path {
        "/v1/models" => Reply::json(
            401,
            serde_json::json!({"error": {"message": format!("invalid api key {echoed}")}}),
        ),
        _ => Reply::json(
            401,
            serde_json::json!({"error": {"message": format!("Bearer {echoed} rejected")}}),
        ),
    })
    .await;
    let d = oc::diagnose(&target(&server.base, Some(&key)), true).await;
    let text = d.to_string();
    assert_eq!(d.auth, AuthState::Failed(401));
    assert!(!text.contains(&key), "{text}");
    assert!(!text.contains("9876543210abcdef"), "{text}");
    assert!(!format!("{d:?}").contains(&key));

    let accepted = serve(|path| match path {
        "/v1/models" => Reply::json(200, serde_json::json!({"data": [{"id": "m"}]})),
        _ => Reply::json(
            200,
            completion(serde_json::json!({"role": "assistant", "content": "OK"})),
        ),
    })
    .await;
    let d = oc::diagnose(&target(&accepted.base, Some(&key)), true).await;
    let text = d.to_string();
    assert_eq!(d.auth, AuthState::Accepted);
    assert!(text.contains("environment variable"), "{text}");
    assert!(!text.contains(&key), "{text}");
}

/// OQ-16 and AC-21: a sleeping server is not asked `/health` (in case that
/// would load the model); the JSON fingerprint records the engine version,
/// the model and the context, never the key.
#[tokio::test]
async fn doctor_spares_a_sleeping_server_and_reports_a_fingerprint() {
    let server = serve(|path| match path {
        "/v1/models" => Reply::json(
            200,
            serde_json::json!({"data": [{"id": "qwen-pack", "status": "unloaded"}]}),
        ),
        "/props" => Reply::json(
            200,
            serde_json::json!({"build_info": "b5000-abc123", "is_sleeping": true,
                               "default_generation_settings": {"n_ctx": 16384}}),
        ),
        _ => Reply::json(200, serde_json::json!({"status": "ok"})),
    })
    .await;
    let key = format!("{}-{}", "fingerprint", "key-55554444");
    let d = oc::diagnose(&target(&server.base, Some(&key)), false).await;
    assert!(matches!(d.health, Health::NotChecked(_)));
    assert!(!server
        .requests
        .lock()
        .unwrap()
        .iter()
        .any(|r| r.path == "/health"));
    assert_eq!(d.server_version.as_deref(), Some("b5000-abc123"));
    assert_eq!(d.sleeping, Some(true));
    assert_eq!(d.context, Some(16_384));
    assert!(d.to_string().contains("Server version:  b5000-abc123"));

    let json = d.to_json();
    assert_eq!(json["server_version"], "b5000-abc123");
    assert_eq!(json["loaded_model"], "qwen-pack");
    assert_eq!(json["model_unloaded"], true);
    assert_eq!(json["context_limit"], 16_384);
    assert_eq!(json["health"], "not_checked");
    assert_eq!(json["key_source"], "environment variable");
    assert!(!json.to_string().contains(&key));
}

// ── Runtime metrics (FR-19, UT-12, AC-20) and capabilities (FR-20, UT-11) ────

fn completion_body() -> serde_json::Value {
    serde_json::json!({
        "id": "c1", "model": "strata",
        "choices": [{"index": 0, "message": {"role": "assistant", "content": "OK"},
                     "finish_reason": "stop"}],
        "usage": {"prompt_tokens": 3, "completion_tokens": 1, "total_tokens": 4}
    })
}

#[tokio::test]
async fn ut12_json_metrics_are_read_and_missing_ones_stay_unknown() {
    use crustly::llm::provider::runtime_metrics;
    let server = serve(|path| match path {
        "/metrics" => Reply::json(
            200,
            serde_json::json!({"strata": {"live_tok_s": 33.0, "last_hit_rate": 0.5}}),
        ),
        _ => Reply::json(404, serde_json::json!({})),
    })
    .await;
    let m = runtime_metrics::fetch(&server.chat_url(), None, Duration::from_secs(2))
        .await
        .unwrap();
    assert_eq!(m.live_tokens_per_second, Some(33.0));
    assert_eq!(m.expert_vram_hit_rate, Some(0.5));
    assert_eq!(m.prefix_cache_hit_rate, None);
    assert_eq!(m.ram_used_bytes, None);
    assert!(m.to_string().contains("RAM used:               unknown"));
    // On demand only: the JSON and the Prometheus form, nothing else.
    let paths: Vec<String> = server
        .requests
        .lock()
        .unwrap()
        .iter()
        .map(|r| r.path.clone())
        .collect();
    assert_eq!(paths, vec!["/metrics", "/metrics"]);
}

#[tokio::test]
async fn ut12_prometheus_metrics_are_read() {
    use crustly::llm::provider::runtime_metrics;
    let server = serve(|_| Reply {
        status: 200,
        headers: vec![("content-type".into(), "text/plain; version=0.0.4".into())],
        delay_head_ms: 0,
        steps: vec![Step::Write(
            b"# TYPE strata:live_tok_s gauge\nstrata:live_tok_s 7.5\n\
              vllm:prefix_cache_hits_total 1\nvllm:prefix_cache_queries_total 4\n"
                .to_vec(),
        )],
    })
    .await;
    let m = runtime_metrics::fetch(&server.chat_url(), None, Duration::from_secs(2))
        .await
        .unwrap();
    assert_eq!(m.live_tokens_per_second, Some(7.5));
    assert_eq!(m.prefix_cache_hit_rate, Some(0.25));
    assert_eq!(m.expert_vram_hit_rate, None);
}

#[tokio::test]
async fn ac20_a_metrics_failure_never_reaches_inference() {
    use crustly::llm::provider::runtime_metrics;
    let server = serve(|path| match path {
        "/metrics" => Reply::json(500, serde_json::json!({"error": {"message": "boom"}})),
        _ => Reply::json(200, completion_body()),
    })
    .await;
    let key = format!("{}-{}", "metrics", "key-12345678");
    let err = runtime_metrics::fetch(&server.chat_url(), Some(&key), Duration::from_secs(2))
        .await
        .unwrap_err();
    assert_eq!(err.to_string(), "metrics unavailable: HTTP 500");
    assert!(!err.to_string().contains(&key));

    let reply = instance(&server, Some(&key))
        .complete(request())
        .await
        .unwrap();
    assert!(matches!(&reply.content[0], ContentBlock::Text { text } if text == "OK"));
}

#[tokio::test]
async fn ut11_doctor_reports_template_capabilities_with_provenance() {
    use crustly::llm::provider::capability::Cap;
    let server = serve(|path| match path {
        "/v1/models" => Reply::json(200, serde_json::json!({"data": [{"id": "strata"}]})),
        "/props" => Reply::json(
            200,
            serde_json::json!({
                "build_info": "b6000",
                "model_path": "/home/someone/packs/model-q4.gguf",
                "chat_template": "{{ messages }}",
                "chat_template_caps": {"supports_tools": false, "supports_system_role": true}
            }),
        ),
        "/health" => Reply::json(200, serde_json::json!({"status": "ok"})),
        _ => Reply::json(200, completion_body()),
    })
    .await;
    let d = oc::diagnose(&target(&server.base, None), true).await;
    let caps = &d.capabilities;
    assert_eq!(caps.model.tools, Cap::Detected(false));
    assert_eq!(caps.model.system_role, Cap::Detected(true));
    assert_eq!(caps.model.parallel_tool_calls, Cap::Unknown);
    assert_eq!(caps.runtime.chat_completions, Cap::Verified(true));
    assert_eq!(caps.fingerprint.engine_version.as_deref(), Some("b6000"));
    assert_eq!(caps.fingerprint.model.as_deref(), Some("strata"));
    assert_eq!(
        caps.fingerprint.model_file.as_deref(),
        Some("model-q4.gguf")
    );
    assert!(d
        .warnings
        .iter()
        .any(|w| w.contains("does not support tools")));
    let text = d.to_string();
    assert!(
        text.contains("Capabilities:    tools no (detected)"),
        "{text}"
    );
    // A negative is reported, not acted on: the doctor still passes.
    assert!(d.is_ok());

    let json = d.to_json();
    assert_eq!(
        json["capabilities"]["model"]["tools"],
        serde_json::json!({"source": "detected", "value": false})
    );
    assert_eq!(
        json["capabilities"]["model"]["parallel_tool_calls"],
        serde_json::json!({"source": "unknown"})
    );
    assert_eq!(json["fingerprint"]["model_file"], "model-q4.gguf");
    assert!(!json.to_string().contains("someone"));
}
