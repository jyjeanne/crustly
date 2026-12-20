---
type: Rust Function
title: nested
resource: src/llm/tools/ls.rs#L347-L356
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/llm/tools/ls/recursive_listing_stops_at_the_default_depth
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/tools/ls/max_depth_is_followed_and_capped
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/tools/ls/a_listing_within_the_limit_has_no_note
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn nested(levels: usize) -> TempDir`

# Called by

- [recursive_listing_stops_at_the_default_depth](../../../../../functions/src/llm/tools/ls/recursive_listing_stops_at_the_default_depth.md)
- [max_depth_is_followed_and_capped](../../../../../functions/src/llm/tools/ls/max_depth_is_followed_and_capped.md)
- [a_listing_within_the_limit_has_no_note](../../../../../functions/src/llm/tools/ls/a_listing_within_the_limit_has_no_note.md)