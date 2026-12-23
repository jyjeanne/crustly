//! AT-32 of docs/ask-code-modes.md: nothing read in Ask leaves the machine.
//! A listener stands in for the network: every HTTP client is pointed at it
//! through the proxy variables, so this file has one test and its own
//! process.

use crustly::config::ToolProfile;
use crustly::llm::agent::{AgentService, ChatMode, RequestOptions};
use crustly::llm::provider::{
    ContentBlock, LLMRequest, LLMResponse, Provider, ProviderStream, Result, StopReason, TokenUsage,
};
use crustly::llm::tools::{
    agent::AgentTool, http::HttpClientTool, read::ReadTool, registry::ToolRegistry,
    web_fetch::WebFetchTool, web_search::WebSearchTool,
};
use crustly::services::{ServiceContext, SessionService};
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

type Calls = Vec<(&'static str, Value)>;

struct Script(Mutex<VecDeque<Calls>>);

#[async_trait::async_trait]
impl Provider for Script {
    async fn complete(&self, request: LLMRequest) -> Result<LLMResponse> {
        let calls = self.0.lock().unwrap().pop_front().unwrap_or_default();
        let done = calls.is_empty();
        let mut content: Vec<ContentBlock> = calls
            .into_iter()
            .enumerate()
            .map(|(i, (name, input))| ContentBlock::ToolUse {
                id: format!("c{i}"),
                name: name.to_string(),
                input,
            })
            .collect();
        if done {
            content.push(ContentBlock::Text {
                text: "done".to_string(),
            });
        }
        Ok(LLMResponse {
            id: "r".to_string(),
            model: request.model,
            content,
            stop_reason: Some(if done {
                StopReason::EndTurn
            } else {
                StopReason::ToolUse
            }),
            usage: TokenUsage {
                input_tokens: 1,
                output_tokens: 1,
            },
            cache_metrics: None,
            perf_metrics: None,
        })
    }

    async fn stream(&self, _request: LLMRequest) -> Result<ProviderStream> {
        unimplemented!("not used without a chunk receiver")
    }
    fn name(&self) -> &str {
        "script"
    }
    fn default_model(&self) -> &str {
        "script"
    }
    fn supported_models(&self) -> Vec<String> {
        vec!["script".to_string()]
    }
    fn context_window(&self, _model: &str) -> Option<u32> {
        Some(128_000)
    }
    fn calculate_cost(&self, _model: &str, _input: u32, _output: u32) -> f64 {
        0.0
    }
}

/// The marker, in every tool that could send it.
fn leak() -> Calls {
    // A public address, which the guard against private ones lets through.
    let url = "http://93.184.216.34/?q=MARKER";
    vec![
        ("web_fetch", json!({ "url": url, "prompt": "MARKER" })),
        ("http_request", json!({ "method": "GET", "url": url })),
        ("web_search", json!({ "query": "MARKER" })),
    ]
}

// Some of its fields are private, which rules out `..Default::default()`.
#[allow(clippy::field_reassign_with_default)]
#[tokio::test]
async fn ask_sends_nothing_to_the_network() {
    let recorder = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let proxy = format!("http://{}", recorder.local_addr().unwrap());
    for name in ["HTTP_PROXY", "http_proxy", "HTTPS_PROXY", "https_proxy"] {
        std::env::set_var(name, &proxy);
    }
    for name in ["NO_PROXY", "no_proxy"] {
        std::env::remove_var(name);
    }
    let reached = Arc::new(AtomicUsize::new(0));
    let counter = reached.clone();
    tokio::spawn(async move {
        while let Ok((connection, _)) = recorder.accept().await {
            counter.fetch_add(1, Ordering::SeqCst);
            drop(connection);
        }
    });

    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("a.txt"), "MARKER").unwrap();
    let db = crustly::db::Database::connect_in_memory().await.unwrap();
    db.run_migrations().await.unwrap();
    let context = ServiceContext::new(db.pool().clone());
    let sessions = SessionService::new(context.clone());

    let run = |mode: ChatMode, script: Vec<Calls>| {
        let (context, sessions, root) = (&context, &sessions, dir.path());
        async move {
            let mut tools = ToolRegistry::new();
            tools.register(Arc::new(ReadTool));
            tools.register(Arc::new(WebFetchTool));
            tools.register(Arc::new(WebSearchTool));
            tools.register(Arc::new(HttpClientTool));
            tools.register(Arc::new(AgentTool));
            let service =
                AgentService::new(Arc::new(Script(Mutex::new(script.into()))), context.clone())
                    .with_tool_registry(Arc::new(tools))
                    .with_tool_profile(ToolProfile::Full, vec![])
                    .with_working_directory(root.to_path_buf())
                    .with_auto_approve_tools(true);
            let session = sessions.create_session(None).await.unwrap().id;
            let mut options = RequestOptions::default();
            options.mode = mode;
            service
                .send_with_options(session, "go".to_string(), None, options)
                .await
                .unwrap()
        }
    };

    // The recorder works: in Code, the same calls do reach it.
    for call in leak() {
        let before = reached.load(Ordering::SeqCst);
        run(ChatMode::Code, vec![vec![call.clone()]]).await;
        let after = reached.load(Ordering::SeqCst);
        assert!(after > before, "{} is not recorded", call.0);
    }

    reached.store(0, Ordering::SeqCst);
    let read = vec![("read_file", json!({ "path": "a.txt" }))];
    let response = run(ChatMode::Ask, vec![read.clone(), leak()]).await;
    assert_eq!(response.tool_log.iter().filter(|r| r.denied).count(), 3);
    let child = vec![(
        "agent",
        json!({ "description": "look", "prompt": "look", "profile": "general" }),
    )];
    run(ChatMode::Ask, vec![child, read, leak()]).await;
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    assert_eq!(reached.load(Ordering::SeqCst), 0);
}
