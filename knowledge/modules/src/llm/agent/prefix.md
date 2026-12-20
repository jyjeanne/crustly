---
type: Rust Module
title: prefix
resource: src/llm/agent/prefix.rs#L1-L298
generated:
  by: okf-rs/0.8.0
relationships:
  imports:
  - target: external/crate-llm-provider-llmrequest
    resolved_by: tree-sitter
    confidence: exact
  - target: external/std-collections-hash-map-defaulthasher
    resolved_by: tree-sitter
    confidence: exact
  - target: external/std-hash-hash-hasher
    resolved_by: tree-sitter
    confidence: exact
  - target: external/std-sync-mutex
    resolved_by: tree-sitter
    confidence: exact
  - target: external/super
    resolved_by: tree-sitter
    confidence: exact
  - target: external/crate-llm-provider-message-tool
    resolved_by: tree-sitter
    confidence: exact
  member_of:
  - target: packages/crustly
    resolved_by: tree-sitter
    confidence: exact
---

# Contains

- [hash_of](../../../../functions/src/llm/agent/prefix/hash_of.md)
- [Snapshot](../../../../classes/src/llm/agent/prefix/Snapshot.md)
- [of](../../../../functions/src/llm/agent/prefix/Snapshot/of.md)
- [PrefixChange](../../../../classes/src/llm/agent/prefix/PrefixChange.md)
- [is_stable](../../../../functions/src/llm/agent/prefix/PrefixChange/is_stable.md)
- [kind](../../../../functions/src/llm/agent/prefix/PrefixChange/kind.md)
- [compare](../../../../functions/src/llm/agent/prefix/compare.md)
- [PrefixStats](../../../../classes/src/llm/agent/prefix/PrefixStats.md)
- [PrefixTracker](../../../../classes/src/llm/agent/prefix/PrefixTracker.md)
- [observe](../../../../functions/src/llm/agent/prefix/PrefixTracker/observe.md)
- [stats](../../../../functions/src/llm/agent/prefix/PrefixTracker/stats.md)
- [tool](../../../../functions/src/llm/agent/prefix/tool.md)
- [request](../../../../functions/src/llm/agent/prefix/request.md)
- [appending_messages_keeps_the_prefix](../../../../functions/src/llm/agent/prefix/appending_messages_keeps_the_prefix.md)
- [the_earliest_change_is_reported](../../../../functions/src/llm/agent/prefix/the_earliest_change_is_reported.md)

# Imports

- `crate::llm::provider::LLMRequest`
- `std::collections::hash_map::DefaultHasher`
- `std::hash::{Hash, Hasher}`
- `std::sync::Mutex`
- `super::*`
- `crate::llm::provider::{Message, Tool}`

# Member of

- [crustly](../../../../packages/crustly.md)