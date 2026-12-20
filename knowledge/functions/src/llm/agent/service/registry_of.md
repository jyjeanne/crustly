---
type: Rust Function
title: registry_of
resource: src/llm/agent/service.rs#L2754-L2763
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/tools/registry/ToolRegistry/new
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/llm/tools/registry/ToolRegistry/register
    resolved_by: tree-sitter-receiver
    confidence: semantic
  called_by:
  - target: functions/src/llm/agent/service/auto_profile_sends_core_tools_on_a_small_window
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/agent/service/auto_profile_sends_every_tool_on_a_large_window
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/agent/service/approval_callback_sees_the_canonical_tool_name
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/agent/service/round_limit_ends_with_an_answer_instead_of_an_error
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/agent/service/cancelling_during_an_approval_prompt_ends_the_request
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/agent/service/verification_sends_the_model_back_to_check_its_edit
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/agent/service/a_claimed_edit_that_was_not_made_is_sent_back
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/agent/service/a_request_that_cannot_edit_is_not_held_back
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/agent/service/verification_is_off_unless_enabled
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/agent/service/tool_work_is_remembered_across_requests
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/agent/service/prefix_tool_rounds_extend_but_are_replayed_as_a_summary
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/agent/service/prefix_a_new_progress_log_changes_the_system_prompt
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/agent/service/prefix_the_final_answer_after_the_round_limit_drops_the_tools
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn registry_of(tools: &[(&'static str, bool)]) -> Arc<ToolRegistry>`

# Calls

- [new](../../../../../functions/src/llm/tools/registry/ToolRegistry/new.md)
- [register](../../../../../functions/src/llm/tools/registry/ToolRegistry/register.md)

# Called by

- [auto_profile_sends_core_tools_on_a_small_window](../../../../../functions/src/llm/agent/service/auto_profile_sends_core_tools_on_a_small_window.md)
- [auto_profile_sends_every_tool_on_a_large_window](../../../../../functions/src/llm/agent/service/auto_profile_sends_every_tool_on_a_large_window.md)
- [approval_callback_sees_the_canonical_tool_name](../../../../../functions/src/llm/agent/service/approval_callback_sees_the_canonical_tool_name.md)
- [round_limit_ends_with_an_answer_instead_of_an_error](../../../../../functions/src/llm/agent/service/round_limit_ends_with_an_answer_instead_of_an_error.md)
- [cancelling_during_an_approval_prompt_ends_the_request](../../../../../functions/src/llm/agent/service/cancelling_during_an_approval_prompt_ends_the_request.md)
- [verification_sends_the_model_back_to_check_its_edit](../../../../../functions/src/llm/agent/service/verification_sends_the_model_back_to_check_its_edit.md)
- [a_claimed_edit_that_was_not_made_is_sent_back](../../../../../functions/src/llm/agent/service/a_claimed_edit_that_was_not_made_is_sent_back.md)
- [a_request_that_cannot_edit_is_not_held_back](../../../../../functions/src/llm/agent/service/a_request_that_cannot_edit_is_not_held_back.md)
- [verification_is_off_unless_enabled](../../../../../functions/src/llm/agent/service/verification_is_off_unless_enabled.md)
- [tool_work_is_remembered_across_requests](../../../../../functions/src/llm/agent/service/tool_work_is_remembered_across_requests.md)
- [prefix_tool_rounds_extend_but_are_replayed_as_a_summary](../../../../../functions/src/llm/agent/service/prefix_tool_rounds_extend_but_are_replayed_as_a_summary.md)
- [prefix_a_new_progress_log_changes_the_system_prompt](../../../../../functions/src/llm/agent/service/prefix_a_new_progress_log_changes_the_system_prompt.md)
- [prefix_the_final_answer_after_the_round_limit_drops_the_tools](../../../../../functions/src/llm/agent/service/prefix_the_final_answer_after_the_round_limit_drops_the_tools.md)