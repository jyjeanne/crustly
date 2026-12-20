---
type: Rust Method
title: with_project_notes
resource: src/llm/agent/service.rs#L759-L762
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/cli/configure_agent_loop
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/agent/service/project_notes_are_added_to_the_system_prompt_when_enabled
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/agent/service/prefix_a_new_progress_log_changes_the_system_prompt
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/agent/service/subagents/ChildTemplate/build
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_agentic_test/run_once
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`pub fn with_project_notes(mut self, enabled: bool) -> Self`

# Called by

- [configure_agent_loop](../../../../../../functions/src/cli/configure_agent_loop.md)
- [project_notes_are_added_to_the_system_prompt_when_enabled](../../../../../../functions/src/llm/agent/service/project_notes_are_added_to_the_system_prompt_when_enabled.md)
- [prefix_a_new_progress_log_changes_the_system_prompt](../../../../../../functions/src/llm/agent/service/prefix_a_new_progress_log_changes_the_system_prompt.md)
- [build](../../../../../../functions/src/llm/agent/service/subagents/ChildTemplate/build.md)
- [run_once](../../../../../../functions/tests/strata_agentic_test/run_once.md)