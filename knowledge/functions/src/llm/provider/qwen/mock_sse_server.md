---
type: Rust Function
title: mock_sse_server
resource: src/llm/provider/qwen.rs#L2007-L2043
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
  called_by:
  - target: functions/src/llm/provider/qwen/stream_assembles_openai_style_tool_call_across_sse_chunks
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/qwen/stream_skips_malformed_sse_chunk_and_continues
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`async fn mock_sse_server(body: String) -> String`

# Calls

- [read](../../../../../functions/tests/strata_agentic_test/Workspace/read.md)

# Called by

- [stream_assembles_openai_style_tool_call_across_sse_chunks](../../../../../functions/src/llm/provider/qwen/stream_assembles_openai_style_tool_call_across_sse_chunks.md)
- [stream_skips_malformed_sse_chunk_and_continues](../../../../../functions/src/llm/provider/qwen/stream_skips_malformed_sse_chunk_and_continues.md)