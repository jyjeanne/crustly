---
type: Rust Function
title: a_listing_within_the_limit_has_no_note
resource: src/llm/tools/ls.rs#L369-L374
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

`async fn a_listing_within_the_limit_has_no_note()`

# Calls

- [nested](../../../../../functions/src/llm/tools/ls/nested.md)
- [ls](../../../../../functions/src/llm/tools/ls/ls.md)