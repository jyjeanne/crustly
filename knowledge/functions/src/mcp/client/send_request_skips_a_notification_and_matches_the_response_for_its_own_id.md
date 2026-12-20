---
type: Rust Function
title: send_request_skips_a_notification_and_matches_the_response_for_its_own_id
resource: src/mcp/client.rs#L455-L494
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
  - target: functions/src/config/credentials/Captured/std-io-write/flush
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/mcp/client/MCPClient/send_request
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`async fn send_request_skips_a_notification_and_matches_the_response_for_its_own_id()`

# Calls

- [take](../../../../functions/src/llm/agent/service/PartialReply/take.md)
- [flush](../../../../functions/src/config/credentials/Captured/std-io-write/flush.md)
- [send_request](../../../../functions/src/mcp/client/MCPClient/send_request.md)