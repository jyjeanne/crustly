---
type: Rust Module
title: deadline
resource: src/llm/provider/deadline.rs#L1-L144
generated:
  by: okf-rs/0.8.0
relationships:
  imports:
  - target: external/super-error-providererror-result
    resolved_by: tree-sitter
    confidence: exact
  - target: external/bytes-bytes
    resolved_by: tree-sitter
    confidence: exact
  - target: external/futures-stream-streamext-as
    resolved_by: tree-sitter
    confidence: exact
  - target: external/std-time-duration
    resolved_by: tree-sitter
    confidence: exact
  - target: external/super
    resolved_by: tree-sitter
    confidence: exact
  - target: external/tokio-io-asyncreadext-asyncwriteext
    resolved_by: tree-sitter
    confidence: exact
  - target: external/tokio-net-tcplistener
    resolved_by: tree-sitter
    confidence: exact
  member_of:
  - target: packages/crustly
    resolved_by: tree-sitter
    confidence: exact
---

# Contains

- [bounded](../../../../functions/src/llm/provider/deadline/bounded.md)
- [send_streaming](../../../../functions/src/llm/provider/deadline/send_streaming.md)
- [idle_bytes](../../../../functions/src/llm/provider/deadline/idle_bytes.md)
- [collect_body](../../../../functions/src/llm/provider/deadline/collect_body.md)
- [drip](../../../../functions/src/llm/provider/deadline/drip.md)
- [an_active_stream_is_not_cut](../../../../functions/src/llm/provider/deadline/an_active_stream_is_not_cut.md)
- [a_silent_stream_times_out](../../../../functions/src/llm/provider/deadline/a_silent_stream_times_out.md)
- [missing_headers_time_out](../../../../functions/src/llm/provider/deadline/missing_headers_time_out.md)

# Imports

- `super::error::{ProviderError, Result}`
- `bytes::Bytes`
- `futures::{Stream, StreamExt as _}`
- `std::time::Duration`
- `super::*`
- `tokio::io::{AsyncReadExt, AsyncWriteExt}`
- `tokio::net::TcpListener`

# Member of

- [crustly](../../../../packages/crustly.md)