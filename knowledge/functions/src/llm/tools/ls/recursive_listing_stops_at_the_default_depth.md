---
type: Rust Function
title: recursive_listing_stops_at_the_default_depth
resource: src/llm/tools/ls.rs#L369-L379
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/tools/ls/nested
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/tools/ls/ls
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`async fn recursive_listing_stops_at_the_default_depth()`

# Calls

- [nested](../../../../../functions/src/llm/tools/ls/nested.md)
- [ls](../../../../../functions/src/llm/tools/ls/ls.md)