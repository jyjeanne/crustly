---
type: Rust Method
title: default
resource: src/config/openai_compatible.rs#L105-L112
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/config/openai_compatible/default_connect_seconds
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/config/openai_compatible/default_headers_seconds
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/config/openai_compatible/default_idle_seconds
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/config/openai_compatible/timeouts_default_and_accept_none
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/llm/provider/openai_compatible/HttpTimeouts/default/default
    resolved_by: tree-sitter-receiver
    confidence: semantic
---

# Signature

`fn default() -> Self`

# Calls

- [default_connect_seconds](../../../../../../functions/src/config/openai_compatible/default_connect_seconds.md)
- [default_headers_seconds](../../../../../../functions/src/config/openai_compatible/default_headers_seconds.md)
- [default_idle_seconds](../../../../../../functions/src/config/openai_compatible/default_idle_seconds.md)

# Called by

- [timeouts_default_and_accept_none](../../../../../../functions/src/config/openai_compatible/timeouts_default_and_accept_none.md)
- [default](../../../../../../functions/src/llm/provider/openai_compatible/HttpTimeouts/default/default.md)