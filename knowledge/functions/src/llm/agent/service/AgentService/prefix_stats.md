---
type: Rust Method
title: prefix_stats
resource: src/llm/agent/service.rs#L1180-L1182
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/agent/prefix/PrefixTracker/stats
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/llm/agent/service/prefix_a_new_progress_log_changes_the_system_prompt
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/agent/service/prefix_the_final_answer_after_the_round_limit_drops_the_tools
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/agent/service/prefix_plain_turns_only_extend_the_prompt
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/agent/service/prefix_tool_rounds_extend_but_are_replayed_as_a_summary
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/agent/service/prefix_the_recall_block_is_not_replayed
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`pub fn prefix_stats(&self) -> super::prefix::PrefixStats`

# Calls

- [stats](../../../../../../functions/src/llm/agent/prefix/PrefixTracker/stats.md)

# Called by

- [prefix_a_new_progress_log_changes_the_system_prompt](../../../../../../functions/src/llm/agent/service/prefix_a_new_progress_log_changes_the_system_prompt.md)
- [prefix_the_final_answer_after_the_round_limit_drops_the_tools](../../../../../../functions/src/llm/agent/service/prefix_the_final_answer_after_the_round_limit_drops_the_tools.md)
- [prefix_plain_turns_only_extend_the_prompt](../../../../../../functions/src/llm/agent/service/prefix_plain_turns_only_extend_the_prompt.md)
- [prefix_tool_rounds_extend_but_are_replayed_as_a_summary](../../../../../../functions/src/llm/agent/service/prefix_tool_rounds_extend_but_are_replayed_as_a_summary.md)
- [prefix_the_recall_block_is_not_replayed](../../../../../../functions/src/llm/agent/service/prefix_the_recall_block_is_not_replayed.md)