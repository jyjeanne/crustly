---
type: Rust Function
title: read_request
resource: tests/openai_compatible_test.rs#L176-L217
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/tui/events/EventHandler/next
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`async fn read_request(socket: &mut tokio::net::TcpStream) -> Option<Recorded>`

# Calls

- [next](../../../functions/src/tui/events/EventHandler/next.md)