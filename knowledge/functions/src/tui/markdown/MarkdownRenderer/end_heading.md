---
type: Rust Method
title: end_heading
resource: src/tui/markdown.rs#L93-L120
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/agent/service/PartialReply/take
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/tui/markdown/MarkdownRenderer/handle_end_tag
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn end_heading(&mut self)`

# Calls

- [take](../../../../../functions/src/llm/agent/service/PartialReply/take.md)

# Called by

- [handle_end_tag](../../../../../functions/src/tui/markdown/MarkdownRenderer/handle_end_tag.md)