---
type: Rust Function
title: claims_a_change
resource: src/llm/agent/middleware.rs#L631-L660
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/llm/agent/middleware/EditClaimGuard/roundmiddleware/on_final_answer
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/agent/middleware/a_change_is_claimed_in_the_first_person_or_passively_about_a_file
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`pub(crate) fn claims_a_change(answer: &str) -> bool`

# Called by

- [on_final_answer](../../../../../functions/src/llm/agent/middleware/EditClaimGuard/roundmiddleware/on_final_answer.md)
- [a_change_is_claimed_in_the_first_person_or_passively_about_a_file](../../../../../functions/src/llm/agent/middleware/a_change_is_claimed_in_the_first_person_or_passively_about_a_file.md)