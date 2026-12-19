//! Tests against a real, running Strata server: spec v1.6 §15.6, RS-01…RS-14.
//!
//! Every test is `#[ignore]`d and skips itself unless
//! `CRUSTLY_TEST_STRATA_ENDPOINT` names the server, so the normal suite never
//! needs a GPU or a runtime. Run them on a pinned release, model and settings:
//!
//! ```bash
//! export CRUSTLY_TEST_STRATA_ENDPOINT=http://127.0.0.1:8080/v1/chat/completions
//! export CRUSTLY_TEST_STRATA_MODEL=strata            # optional
//! export CRUSTLY_TEST_STRATA_KEY=...                 # only if the server needs one
//! export CRUSTLY_TEST_STRATA_REPORT=strata-report.jsonl   # optional
//! cargo test --features openai --test strata_real_test -- --ignored --test-threads=1
//! ```
//!
//! Some checks need an operator: RS-06 (restart the runtime while the test
//! waits, `CRUSTLY_TEST_STRATA_RESTART=1`) and RS-08 (run once per topology
//! T1–T4, naming it in `CRUSTLY_TEST_STRATA_TOPOLOGY`). RS-07 checks the mode
//! the server runs in (key or no key); run it once in each.
//!
//! Each test records what it observed, one JSON line per test ID, in
//! `CRUSTLY_TEST_STRATA_REPORT` (and on stdout). The key is never recorded.
//! Most of what §15.6 asks is to *observe* (keep-alive format, `timings`
//! names, the Host-check body): those tests record and assert only what the
//! integration relies on.

use crustly::llm::provider::openai_compatible::{
    self as oc, AuthState, DoctorTarget, HostCheck, HttpTimeouts, InferenceState, Reachability,
};
use crustly::llm::provider::{
    ContentBlock, ContentDelta, ErrorCategory, LLMRequest, Message, OpenAIProvider, Provider,
    StreamEvent, Tool,
};
use futures::StreamExt;
use serde_json::{json, Value};
use std::io::Write as _;
use std::time::{Duration, Instant};

// ── Setup ────────────────────────────────────────────────────────────────────

struct Strata {
    endpoint: reqwest::Url,
    model: String,
    key: Option<String>,
}

/// The server under test, or `None` (the test then returns early).
fn strata() -> Option<Strata> {
    let raw = std::env::var("CRUSTLY_TEST_STRATA_ENDPOINT").ok()?;
    let raw = raw.trim();
    if raw.is_empty() {
        return None;
    }
    let endpoint = reqwest::Url::parse(&oc::normalize_legacy_base_url(raw))
        .expect("CRUSTLY_TEST_STRATA_ENDPOINT is not a URL");
    let model = std::env::var("CRUSTLY_TEST_STRATA_MODEL")
        .ok()
        .filter(|m| !m.trim().is_empty())
        .unwrap_or_else(|| "strata".to_string());
    let key = std::env::var("CRUSTLY_TEST_STRATA_KEY")
        .ok()
        .filter(|k| !k.trim().is_empty());
    Some(Strata {
        endpoint,
        model,
        key,
    })
}

macro_rules! strata_or_skip {
    () => {
        match strata() {
            Some(s) => s,
            None => {
                eprintln!("skipped: CRUSTLY_TEST_STRATA_ENDPOINT is not set");
                return;
            }
        }
    };
}

fn timeouts() -> HttpTimeouts {
    HttpTimeouts {
        connect: Duration::from_secs(5),
        // A cold start loads the model before the first byte.
        response_headers: Duration::from_secs(300),
        stream_idle: Duration::from_secs(120),
        request: None,
    }
}

impl Strata {
    fn provider_with_key(&self, key: Option<String>) -> OpenAIProvider {
        OpenAIProvider::compatible(
            "strata",
            self.endpoint.clone(),
            key,
            self.model.clone(),
            timeouts(),
            true,
            None,
        )
    }

    fn provider(&self) -> OpenAIProvider {
        self.provider_with_key(self.key.clone())
    }

    fn target(&self, key: Option<String>) -> DoctorTarget {
        DoctorTarget {
            name: "strata".to_string(),
            endpoint: self.endpoint.clone(),
            api_key: key,
            key_source: None,
            label: self.model.clone(),
            configured_context: None,
            timeouts: timeouts(),
        }
    }

    fn request(&self, prompt: &str, max_tokens: u32) -> LLMRequest {
        LLMRequest::new(self.model.clone(), vec![Message::user(prompt)])
            .with_max_tokens(max_tokens)
            .with_temperature(0.0)
    }

    /// A raw POST to the Chat Completions endpoint, for what the provider
    /// does not expose (the bytes of the stream, `tool_choice`, headers).
    fn raw(&self, body: &Value) -> reqwest::RequestBuilder {
        let client = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(5))
            .timeout(Duration::from_secs(600))
            .build()
            .unwrap();
        let mut req = client.post(self.endpoint.clone()).json(body);
        if let Some(key) = &self.key {
            req = req.bearer_auth(key);
        }
        req
    }
}

/// Record an observation for the compatibility report.
fn record(id: &str, observed: Value) {
    let line = json!({ "test": id, "observed": observed }).to_string();
    println!("{line}");
    if let Ok(path) = std::env::var("CRUSTLY_TEST_STRATA_REPORT") {
        if let Ok(mut file) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
        {
            let _ = writeln!(file, "{line}");
        }
    }
}

struct Streamed {
    text: String,
    first_text_after: Option<Duration>,
    total: Duration,
    completed: bool,
    events: Vec<StreamEvent>,
}

async fn stream_all(provider: &OpenAIProvider, request: LLMRequest) -> Streamed {
    let start = Instant::now();
    let mut stream = provider.stream(request).await.expect("stream refused");
    let mut out = Streamed {
        text: String::new(),
        first_text_after: None,
        total: Duration::ZERO,
        completed: false,
        events: Vec::new(),
    };
    while let Some(item) = stream.next().await {
        let event = item.expect("stream error");
        if let StreamEvent::ContentBlockDelta {
            delta: ContentDelta::TextDelta { text },
            ..
        } = &event
        {
            if out.first_text_after.is_none() && !text.is_empty() {
                out.first_text_after = Some(start.elapsed());
            }
            out.text.push_str(text);
        }
        if matches!(event, StreamEvent::MessageStop) {
            out.completed = true;
        }
        out.events.push(event);
    }
    out.total = start.elapsed();
    out
}

fn text_of(content: &[ContentBlock]) -> String {
    content
        .iter()
        .filter_map(|b| match b {
            ContentBlock::Text { text } => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

fn read_tool() -> Tool {
    Tool {
        name: "read_file".to_string(),
        description: "Read a file of the project and return its contents.".to_string(),
        input_schema: json!({
            "type": "object",
            "properties": {"path": {"type": "string", "description": "Path of the file"}},
            "required": ["path"]
        }),
    }
}

fn millis(d: Option<Duration>) -> Value {
    d.map_or(Value::Null, |d| json!(d.as_millis() as u64))
}

// ── RS-01 … RS-14 ────────────────────────────────────────────────────────────

/// RS-01 — connection: the diagnostic reports a reachable, accepting server.
#[tokio::test]
#[ignore = "needs a running Strata server (CRUSTLY_TEST_STRATA_ENDPOINT)"]
async fn rs01_connection() {
    let s = strata_or_skip!();
    let d = oc::diagnose(&s.target(s.key.clone()), true).await;
    record("RS-01", d.to_json());
    assert_eq!(d.reachability, Reachability::Reachable, "{d}");
    assert!(
        matches!(d.auth, AuthState::Accepted | AuthState::NotRequired),
        "{d}"
    );
    assert_eq!(d.host_check, HostCheck::Accepted, "{d}");
    assert_eq!(d.inference, InferenceState::Successful, "{d}");
}

/// RS-02 — discovery: version, model and context limit, as the fingerprint.
#[tokio::test]
#[ignore = "needs a running Strata server (CRUSTLY_TEST_STRATA_ENDPOINT)"]
async fn rs02_discovery() {
    let s = strata_or_skip!();
    let d = oc::diagnose(&s.target(s.key.clone()), false).await;
    // Runtime metrics (FR-19): names and values only, to confirm the names.
    let metrics = crustly::llm::provider::runtime_metrics::fetch(
        &s.endpoint,
        s.key.as_deref(),
        Duration::from_secs(10),
    )
    .await
    .map_or_else(|e| json!({"error": e.to_string()}), |m| json!(m));
    let mut observed = d.to_json();
    observed["runtime_metrics"] = metrics;
    record("RS-02", observed);
    assert_eq!(d.reachability, Reachability::Reachable, "{d}");
    // Recorded, not required: which of these a release reports is what this
    // test is for. A context limit is what budgeting relies on.
    if d.context.is_none() {
        eprintln!("RS-02: no context limit discovered; set context_window in the config");
    }
}

/// RS-03 — non-streaming and streaming inference; a long reply streams
/// incrementally (first text well before the end).
#[tokio::test]
#[ignore = "needs a running Strata server (CRUSTLY_TEST_STRATA_ENDPOINT)"]
async fn rs03_inference() {
    let s = strata_or_skip!();
    let p = s.provider();

    let reply = p
        .complete(s.request("Reply with the single word: ready", 16))
        .await
        .expect("non-streaming request failed");
    let short = text_of(&reply.content);
    assert!(!short.trim().is_empty(), "empty non-streaming reply");

    let long = stream_all(
        &p,
        s.request(
            "Write a detailed essay of at least 800 words about the history of the \
             printing press. Do not stop early.",
            1_200,
        ),
    )
    .await;
    let output_tokens = long.events.iter().find_map(|e| match e {
        StreamEvent::MessageDelta { usage, .. } => Some(usage.output_tokens),
        _ => None,
    });
    record(
        "RS-03",
        json!({
            "non_streaming_text": short.chars().take(80).collect::<String>(),
            "stream_chars": long.text.chars().count(),
            "output_tokens": output_tokens,
            "first_text_ms": millis(long.first_text_after),
            "total_ms": long.total.as_millis() as u64,
            "completed": long.completed,
        }),
    );
    assert!(long.completed, "the stream did not complete");
    let first = long.first_text_after.expect("no text streamed");
    assert!(
        first < long.total / 2,
        "first text at {first:?} of {:?}: not incremental",
        long.total
    );
}

/// RS-04 — a tool round trip: a native call, then an answer from its result.
#[tokio::test]
#[ignore = "needs a running Strata server (CRUSTLY_TEST_STRATA_ENDPOINT)"]
async fn rs04_tool_round_trip() {
    let s = strata_or_skip!();
    let p = s.provider();
    let question = "What does the file notes.txt say? Use the read_file tool.";
    let first = p
        .complete(s.request(question, 256).with_tools(vec![read_tool()]))
        .await
        .expect("tool request failed");
    let call = first.content.iter().find_map(|b| match b {
        ContentBlock::ToolUse { id, name, input } => {
            Some((id.clone(), name.clone(), input.clone()))
        }
        _ => None,
    });
    let Some((id, name, input)) = call else {
        record(
            "RS-04",
            json!({"tool_call": false, "text": text_of(&first.content)}),
        );
        panic!("the model answered without calling the tool");
    };
    assert_eq!(name, "read_file");
    assert!(
        input.get("path").and_then(Value::as_str).is_some(),
        "{input}"
    );

    let messages = vec![
        Message::user(question),
        Message {
            role: crustly::llm::provider::Role::Assistant,
            content: first.content.clone(),
        },
        Message {
            role: crustly::llm::provider::Role::User,
            content: vec![ContentBlock::ToolResult {
                tool_use_id: id.clone(),
                content: "The launch code word is PELICAN.".to_string(),
                is_error: None,
            }],
        },
    ];
    let second = p
        .complete(
            LLMRequest::new(s.model.clone(), messages)
                .with_max_tokens(128)
                .with_temperature(0.0)
                .with_tools(vec![read_tool()]),
        )
        .await
        .expect("request with the tool result failed");
    let answer = text_of(&second.content);
    record(
        "RS-04",
        json!({"tool_call": true, "call_id": id, "input": input, "answer": answer}),
    );
    assert!(
        answer.to_uppercase().contains("PELICAN"),
        "the answer ignores the tool result: {answer}"
    );
}

/// RS-05 — cancellation: dropping the stream frees the slot; the next
/// request is served at once.
#[tokio::test]
#[ignore = "needs a running Strata server (CRUSTLY_TEST_STRATA_ENDPOINT)"]
async fn rs05_cancellation_frees_the_slot() {
    let s = strata_or_skip!();
    let p = s.provider();
    let mut stream = p
        .stream(s.request("Count from 1 to 5000, one number per line.", 4_000))
        .await
        .expect("stream refused");
    let mut got_text = false;
    while let Some(Ok(event)) = stream.next().await {
        if matches!(event, StreamEvent::ContentBlockDelta { .. }) {
            got_text = true;
            break;
        }
    }
    assert!(got_text, "no text before cancelling");
    let cancelled_at = Instant::now();
    drop(stream);

    // With one slot, this waits for the cancelled generation unless the
    // server noticed the closed connection.
    let next = p
        .complete(s.request("Reply with the single word: next", 8))
        .await
        .expect("the request after cancelling failed");
    let after = cancelled_at.elapsed();
    record(
        "RS-05",
        json!({"next_reply_ms": after.as_millis() as u64, "text": text_of(&next.content)}),
    );
    assert!(
        after < Duration::from_secs(30),
        "the next request took {after:?}: the slot may still be generating"
    );
}

/// RS-06 — runtime restart: requests fail cleanly while it is down and
/// succeed once it is back, with no restart of Crustly.
#[tokio::test]
#[ignore = "needs a running Strata server and an operator (CRUSTLY_TEST_STRATA_RESTART=1)"]
async fn rs06_runtime_restart() {
    let s = strata_or_skip!();
    if std::env::var("CRUSTLY_TEST_STRATA_RESTART").as_deref() != Ok("1") {
        eprintln!("skipped: set CRUSTLY_TEST_STRATA_RESTART=1 and restart the runtime when asked");
        return;
    }
    let p = s.provider();
    p.complete(s.request("Reply with: ok", 8))
        .await
        .expect("the server must be up at the start");
    eprintln!("RS-06: restart the Strata runtime now (waiting up to 5 minutes)");

    let deadline = Instant::now() + Duration::from_secs(300);
    let mut down_category = None;
    while Instant::now() < deadline && down_category.is_none() {
        if let Err(e) = p.complete(s.request("Reply with: ok", 8)).await {
            down_category = Some(e.category());
        } else {
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
    }
    let down = down_category.expect("the server never went down");
    let mut back_after = None;
    let down_at = Instant::now();
    while Instant::now() < deadline {
        if p.complete(s.request("Reply with: ok", 8)).await.is_ok() {
            back_after = Some(down_at.elapsed());
            break;
        }
        tokio::time::sleep(Duration::from_secs(2)).await;
    }
    record(
        "RS-06",
        json!({"error_while_down": format!("{down:?}"), "back_after_ms": millis(back_after)}),
    );
    assert!(
        matches!(
            down,
            ErrorCategory::Connection | ErrorCategory::RuntimeBusy | ErrorCategory::Timeout
        ),
        "unexpected category while down: {down:?}"
    );
    assert!(back_after.is_some(), "the server did not come back in time");
}

/// RS-07 — authentication: with a key configured on the server, no key and
/// a wrong key are refused and named so; without one, requests need none.
#[tokio::test]
#[ignore = "needs a running Strata server (CRUSTLY_TEST_STRATA_ENDPOINT)"]
async fn rs07_authentication() {
    let s = strata_or_skip!();
    match &s.key {
        Some(_) => {
            let missing = oc::diagnose(&s.target(None), false).await;
            let wrong_key = format!("{}-{}", "wrong", "0000000000000000");
            let wrong = oc::diagnose(&s.target(Some(wrong_key.clone())), false).await;
            let refused = s
                .provider_with_key(Some(wrong_key))
                .complete(s.request("Reply with: ok", 8))
                .await
                .expect_err("a wrong key was accepted");
            record(
                "RS-07",
                json!({
                    "mode": "key required",
                    "without_key": format!("{:?}", missing.auth),
                    "wrong_key": format!("{:?}", wrong.auth),
                    "request_error": format!("{:?}", refused.category()),
                }),
            );
            assert!(
                matches!(wrong.auth, AuthState::Failed(401 | 403)),
                "{wrong}"
            );
            assert_eq!(refused.category(), ErrorCategory::Authentication);
        }
        None => {
            let d = oc::diagnose(&s.target(None), false).await;
            record(
                "RS-07",
                json!({"mode": "no key", "auth": format!("{:?}", d.auth)}),
            );
            assert_eq!(d.auth, AuthState::NotRequired, "{d}");
        }
    }
}

/// RS-08 — Host check, per topology (T1–T4): run once in each, named in
/// `CRUSTLY_TEST_STRATA_TOPOLOGY`.
#[tokio::test]
#[ignore = "needs a running Strata server (CRUSTLY_TEST_STRATA_ENDPOINT)"]
async fn rs08_host_check_per_topology() {
    let s = strata_or_skip!();
    let topology =
        std::env::var("CRUSTLY_TEST_STRATA_TOPOLOGY").unwrap_or_else(|_| "unnamed".to_string());
    let d = oc::diagnose(&s.target(s.key.clone()), true).await;
    record(
        "RS-08",
        json!({
            "topology": topology,
            "endpoint_is_loopback": oc::endpoint_is_loopback(&s.endpoint),
            "host_check": format!("{:?}", d.host_check),
            "inference": format!("{:?}", d.inference),
            "warnings": d.warnings,
        }),
    );
    assert_eq!(d.host_check, HostCheck::Accepted, "{d}");
}

/// RS-09 — first-token latency with a stable prefix (second request reuses
/// the prompt cache) and an unstable one (prefix changes every request).
#[tokio::test]
#[ignore = "needs a running Strata server (CRUSTLY_TEST_STRATA_ENDPOINT)"]
async fn rs09_first_token_latency() {
    let s = strata_or_skip!();
    let p = s.provider();
    let context =
        "Background: ".to_string() + &"The quick brown fox jumps over the lazy dog. ".repeat(150);
    let ask = |prefix: &str| {
        LLMRequest::new(
            s.model.clone(),
            vec![Message::user(format!(
                "{prefix}\n\nReply with the single word: done"
            ))],
        )
        .with_system(context.clone())
        .with_max_tokens(8)
        .with_temperature(0.0)
    };
    let cold = stream_all(&p, ask("Request A")).await;
    let stable = stream_all(&p, ask("Request A")).await;
    let unstable = LLMRequest::new(
        s.model.clone(),
        vec![Message::user("Reply with the single word: done")],
    )
    .with_system(format!("Nonce {:?}. {context}", Instant::now()))
    .with_max_tokens(8)
    .with_temperature(0.0);
    let unstable = stream_all(&p, unstable).await;
    record(
        "RS-09",
        json!({
            "first_ms_cold": millis(cold.first_text_after),
            "first_ms_stable_prefix": millis(stable.first_text_after),
            "first_ms_unstable_prefix": millis(unstable.first_text_after),
        }),
    );
    assert!(cold.completed && stable.completed && unstable.completed);
}

/// RS-10 — `[DONE]` and EOF: what ends a stream, and that the provider
/// calls it complete.
#[tokio::test]
#[ignore = "needs a running Strata server (CRUSTLY_TEST_STRATA_ENDPOINT)"]
async fn rs10_done_and_eof() {
    let s = strata_or_skip!();
    let body = json!({
        "model": s.model, "stream": true, "max_tokens": 16, "temperature": 0,
        "messages": [{"role": "user", "content": "Reply with: ok"}]
    });
    let response = s.raw(&body).send().await.expect("request failed");
    let content_type = response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .map(str::to_string);
    let raw = response.text().await.expect("body");
    let lines: Vec<&str> = raw.lines().filter(|l| !l.trim().is_empty()).collect();
    let has_done = lines.iter().any(|l| l.trim() == "data: [DONE]");
    let finish = lines.iter().rev().find_map(|l| {
        let v: Value = serde_json::from_str(l.strip_prefix("data:")?.trim()).ok()?;
        v["choices"][0]["finish_reason"]
            .as_str()
            .map(str::to_string)
    });
    let provider = stream_all(&s.provider(), s.request("Reply with: ok", 16)).await;
    record(
        "RS-10",
        json!({
            "content_type": content_type,
            "done_sentinel": has_done,
            "last_finish_reason": finish,
            "last_line": lines.last().map(|l| l.chars().take(120).collect::<String>()),
            "provider_complete": provider.completed,
        }),
    );
    assert!(has_done || finish.is_some(), "no completion signal at all");
    assert!(provider.completed);
}

/// RS-11 — keep-alive format during a long prefill (comment lines, empty
/// `data:` events or nothing).
#[tokio::test]
#[ignore = "needs a running Strata server (CRUSTLY_TEST_STRATA_ENDPOINT)"]
async fn rs11_keep_alive_format() {
    let s = strata_or_skip!();
    let long = "Lorem ipsum dolor sit amet, consectetur adipiscing elit. ".repeat(600);
    let body = json!({
        "model": s.model, "stream": true, "max_tokens": 8, "temperature": 0,
        "messages": [{"role": "user", "content": format!("{long}\n\nReply with: ok")}]
    });
    let start = Instant::now();
    let mut response = s.raw(&body).send().await.expect("request failed");
    let headers_after = start.elapsed();
    let mut comments = Vec::new();
    let mut other = Vec::new();
    let mut first_data_after = None;
    let mut buffer = String::new();
    while let Some(chunk) = response.chunk().await.expect("body") {
        buffer.push_str(&String::from_utf8_lossy(&chunk));
        while let Some(pos) = buffer.find('\n') {
            let line: String = buffer.drain(..=pos).collect();
            let line = line.trim_end();
            if line.starts_with(':') {
                comments.push(line.chars().take(40).collect::<String>());
            } else if line.starts_with("data:") {
                first_data_after.get_or_insert(start.elapsed());
            } else if !line.is_empty() {
                other.push(line.chars().take(40).collect::<String>());
            }
        }
    }
    comments.dedup();
    other.dedup();
    record(
        "RS-11",
        json!({
            "headers_ms": headers_after.as_millis() as u64,
            "first_data_ms": millis(first_data_after),
            "comment_lines": comments,
            "other_fields": other,
        }),
    );
    assert!(first_data_after.is_some(), "no data events");
}

/// RS-12 — `timings`: the field names a release sends, and that they reach
/// `PerfMetrics` (B.8).
#[tokio::test]
#[ignore = "needs a running Strata server (CRUSTLY_TEST_STRATA_ENDPOINT)"]
async fn rs12_timings_names() {
    let s = strata_or_skip!();
    let body = json!({
        "model": s.model, "stream": false, "max_tokens": 16, "temperature": 0,
        "messages": [{"role": "user", "content": "Reply with: ok"}]
    });
    let value: Value = s
        .raw(&body)
        .send()
        .await
        .expect("request failed")
        .json()
        .await
        .expect("not JSON");
    let names: Vec<String> = value
        .get("timings")
        .and_then(Value::as_object)
        .map(|o| o.keys().cloned().collect())
        .unwrap_or_default();
    let reply = s
        .provider()
        .complete(s.request("Reply with: ok", 16))
        .await
        .expect("request failed");
    let streamed = stream_all(&s.provider(), s.request("Reply with: ok", 16)).await;
    let streamed_perf = streamed.events.iter().find_map(|e| match e {
        StreamEvent::MessageDelta { perf_metrics, .. } => perf_metrics.clone(),
        _ => None,
    });
    record(
        "RS-12",
        json!({
            "timings_names": names,
            "perf_metrics_complete": reply.perf_metrics,
            "perf_metrics_stream": streamed_perf,
        }),
    );
    if oc::timings_from_value(&value).is_some() {
        assert!(reply.perf_metrics.is_some(), "timings sent but not read");
    }
}

/// RS-13 — `tool_choice`: which values the server honours. Crustly sends
/// only `auto`; the others are recorded for later use.
#[tokio::test]
#[ignore = "needs a running Strata server (CRUSTLY_TEST_STRATA_ENDPOINT)"]
async fn rs13_tool_choice() {
    let s = strata_or_skip!();
    let tool = json!({
        "type": "function",
        "function": {
            "name": "read_file",
            "description": "Read a file of the project.",
            "parameters": read_tool().input_schema,
        }
    });
    let mut observed = serde_json::Map::new();
    let choices = [
        ("auto", json!("auto")),
        ("none", json!("none")),
        ("required", json!("required")),
        (
            "named",
            json!({"type": "function", "function": {"name": "read_file"}}),
        ),
    ];
    for (label, choice) in choices {
        let body = json!({
            "model": s.model, "stream": false, "max_tokens": 128, "temperature": 0,
            "tools": [tool], "tool_choice": choice,
            "messages": [{"role": "user", "content": "What does notes.txt say?"}]
        });
        let response = s.raw(&body).send().await.expect("request failed");
        let status = response.status().as_u16();
        let value: Value = response.json().await.unwrap_or(Value::Null);
        let calls = value["choices"][0]["message"]["tool_calls"]
            .as_array()
            .map_or(0, Vec::len);
        observed.insert(
            label.to_string(),
            json!({"status": status, "tool_calls": calls}),
        );
    }
    let auto = observed["auto"].clone();
    record("RS-13", Value::Object(observed));
    assert_eq!(auto["status"], 200, "tool_choice=auto refused");
}

/// RS-14 — error bodies: the Host-check 403 and context overflow, and the
/// categories Crustly maps them to.
#[tokio::test]
#[ignore = "needs a running Strata server (CRUSTLY_TEST_STRATA_ENDPOINT)"]
async fn rs14_host_check_and_overflow_bodies() {
    let s = strata_or_skip!();
    let body = json!({
        "model": s.model, "stream": false, "max_tokens": 8,
        "messages": [{"role": "user", "content": "Reply with: ok"}]
    });
    let host = s
        .raw(&body)
        .header(reqwest::header::HOST, "not-allowed.example")
        .send()
        .await
        .expect("request failed");
    let host_status = host.status().as_u16();
    let host_body: String = host
        .text()
        .await
        .unwrap_or_default()
        .chars()
        .take(300)
        .collect();

    let d = oc::diagnose(&s.target(s.key.clone()), false).await;
    let context = d.context.unwrap_or(32_768) as usize;
    // Roughly two tokens a word: well past the window.
    let huge = "overflow ".repeat(context * 2);
    let overflow_raw = s
        .raw(&json!({
            "model": s.model, "stream": false, "max_tokens": 8,
            "messages": [{"role": "user", "content": huge}]
        }))
        .send()
        .await
        .expect("request failed");
    let overflow_status = overflow_raw.status().as_u16();
    let overflow_body: String = overflow_raw
        .text()
        .await
        .unwrap_or_default()
        .chars()
        .take(300)
        .collect();
    let mapped = s
        .provider()
        .complete(LLMRequest::new(s.model.clone(), vec![Message::user(huge)]).with_max_tokens(8))
        .await
        .err()
        .map(|e| format!("{:?}", e.category()));
    record(
        "RS-14",
        json!({
            "host_check": {"status": host_status, "body": host_body},
            "overflow": {"status": overflow_status, "body": overflow_body, "category": mapped},
        }),
    );
    assert_eq!(
        mapped.as_deref(),
        Some("Context"),
        "an overflow must map to the Context category"
    );
}
