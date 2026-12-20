---
type: Rust Function
title: max_depth_is_followed_and_capped
resource: src/llm/tools/ls.rs#L382-L403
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

`async fn max_depth_is_followed_and_capped()`

# Calls

- [nested](../../../../../functions/src/llm/tools/ls/nested.md)
- [ls](../../../../../functions/src/llm/tools/ls/ls.md)