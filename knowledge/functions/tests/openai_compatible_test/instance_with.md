---
type: Rust Function
title: instance_with
resource: tests/openai_compatible_test.rs#L234-L249
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/openai/OpenAIProvider/compatible
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/Server/chat_url
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/tests/openai_compatible_test/instance
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/ac16_context_window_discovery_and_clamping
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/discovery_failure_leaves_the_configured_window
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/ac06_keep_alives_reset_the_idle_timer_and_a_stall_times_out
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/fr05_response_header_timeout
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn instance_with( server: &Server, key: Option<&str>, t: HttpTimeouts, context: Option<u32>, ) -> OpenAIProvider`

# Calls

- [compatible](../../../functions/src/llm/provider/openai/OpenAIProvider/compatible.md)
- [chat_url](../../../functions/tests/openai_compatible_test/Server/chat_url.md)

# Called by

- [instance](../../../functions/tests/openai_compatible_test/instance.md)
- [ac16_context_window_discovery_and_clamping](../../../functions/tests/openai_compatible_test/ac16_context_window_discovery_and_clamping.md)
- [discovery_failure_leaves_the_configured_window](../../../functions/tests/openai_compatible_test/discovery_failure_leaves_the_configured_window.md)
- [ac06_keep_alives_reset_the_idle_timer_and_a_stall_times_out](../../../functions/tests/openai_compatible_test/ac06_keep_alives_reset_the_idle_timer_and_a_stall_times_out.md)
- [fr05_response_header_timeout](../../../functions/tests/openai_compatible_test/fr05_response_header_timeout.md)