---
type: Rust Module
title: capability
resource: src/llm/provider/capability.rs#L1-L390
generated:
  by: okf-rs/0.8.0
relationships:
  imports:
  - target: external/serde-serialize
    resolved_by: tree-sitter
    confidence: exact
  - target: external/serde-json-value
    resolved_by: tree-sitter
    confidence: exact
  - target: external/sha2-digest-sha256
    resolved_by: tree-sitter
    confidence: exact
  - target: external/super
    resolved_by: tree-sitter
    confidence: exact
  - target: external/serde-json-json
    resolved_by: tree-sitter
    confidence: exact
  member_of:
  - target: packages/crustly
    resolved_by: tree-sitter
    confidence: exact
---

# Contains

- [Cap](../../../../classes/src/llm/provider/capability/Cap.md)
- [value](../../../../functions/src/llm/provider/capability/Cap/value.md)
- [rank](../../../../functions/src/llm/provider/capability/Cap/rank.md)
- [merge](../../../../functions/src/llm/provider/capability/Cap/merge.md)
- [label](../../../../functions/src/llm/provider/capability/Cap/label.md)
- [Fingerprint](../../../../classes/src/llm/provider/capability/Fingerprint.md)
- [from_props](../../../../functions/src/llm/provider/capability/Fingerprint/from_props.md)
- [is_known](../../../../functions/src/llm/provider/capability/Fingerprint/is_known.md)
- [ModelCapabilities](../../../../classes/src/llm/provider/capability/ModelCapabilities.md)
- [RuntimeCapabilities](../../../../classes/src/llm/provider/capability/RuntimeCapabilities.md)
- [Capabilities](../../../../classes/src/llm/provider/capability/Capabilities.md)
- [reset_unless_declared](../../../../functions/src/llm/provider/capability/reset_unless_declared.md)
- [detect_from_props](../../../../functions/src/llm/provider/capability/Capabilities/detect_from_props.md)
- [rebind](../../../../functions/src/llm/provider/capability/Capabilities/rebind.md)
- [any_known](../../../../functions/src/llm/provider/capability/Capabilities/any_known.md)
- [summary](../../../../functions/src/llm/provider/capability/Capabilities/summary.md)
- [unknown_is_neither_yes_nor_no](../../../../functions/src/llm/provider/capability/unknown_is_neither_yes_nor_no.md)
- [stronger_evidence_wins_and_a_verified_no_stays](../../../../functions/src/llm/provider/capability/stronger_evidence_wins_and_a_verified_no_stays.md)
- [template_caps_are_detected_and_missing_ones_stay_unknown](../../../../functions/src/llm/provider/capability/template_caps_are_detected_and_missing_ones_stay_unknown.md)
- [a_server_without_template_caps_knows_nothing](../../../../functions/src/llm/provider/capability/a_server_without_template_caps_knows_nothing.md)
- [a_new_fingerprint_forgets_what_the_old_one_taught](../../../../functions/src/llm/provider/capability/a_new_fingerprint_forgets_what_the_old_one_taught.md)
- [caps_serialize_with_their_source](../../../../functions/src/llm/provider/capability/caps_serialize_with_their_source.md)
- [tool_call_recovery_is_part_of_the_fingerprint](../../../../functions/src/llm/provider/capability/tool_call_recovery_is_part_of_the_fingerprint.md)

# Imports

- `serde::Serialize`
- `serde_json::Value`
- `sha2::{Digest, Sha256}`
- `super::*`
- `serde_json::json`

# Member of

- [crustly](../../../../packages/crustly.md)