---
type: Rust Method
title: rank
resource: src/llm/provider/capability.rs#L44-L51
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/llm/provider/capability/Cap/merge
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/capability/stronger_evidence_wins_and_a_verified_no_stays
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn rank(self) -> u8`

# Called by

- [merge](../../../../../../functions/src/llm/provider/capability/Cap/merge.md)
- [stronger_evidence_wins_and_a_verified_no_stays](../../../../../../functions/src/llm/provider/capability/stronger_evidence_wins_and_a_verified_no_stays.md)