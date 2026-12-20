---
type: Rust Function
title: send_request_errors_when_the_server_process_is_gone
resource: src/mcp/client.rs#L500-L526
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/agent/service/PartialReply/take
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/mcp/client/MCPClient/send_request
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`async fn send_request_errors_when_the_server_process_is_gone()`

# Calls

- [take](../../../../functions/src/llm/agent/service/PartialReply/take.md)
- [send_request](../../../../functions/src/mcp/client/MCPClient/send_request.md)