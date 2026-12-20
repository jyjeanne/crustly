---
type: Rust Function
title: mock_server
resource: src/memory/embed.rs#L327-L346
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/tests/strata_agentic_test/Workspace/read
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIProvider/send
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`async fn mock_server( status: &'static str, body: String, ) -> (String, tokio::sync::oneshot::Receiver<String>)`

# Calls

- [read](../../../../functions/tests/strata_agentic_test/Workspace/read.md)
- [send](../../../../functions/src/llm/provider/openai/OpenAIProvider/send.md)