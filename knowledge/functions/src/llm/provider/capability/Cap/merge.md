---
type: Rust Method
title: merge
resource: src/llm/provider/capability.rs#L59-L65
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/capability/Cap/rank
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/llm/provider/capability/stronger_evidence_wins_and_a_verified_no_stays
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/diagnose
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`pub fn merge(self, other: Cap) -> Cap`

# Calls

- [rank](../../../../../../functions/src/llm/provider/capability/Cap/rank.md)

# Called by

- [stronger_evidence_wins_and_a_verified_no_stays](../../../../../../functions/src/llm/provider/capability/stronger_evidence_wins_and_a_verified_no_stays.md)
- [diagnose](../../../../../../functions/src/llm/provider/openai_compatible/diagnose.md)