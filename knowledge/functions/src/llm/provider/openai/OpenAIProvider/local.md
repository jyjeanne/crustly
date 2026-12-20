---
type: Rust Method
title: local
resource: src/llm/provider/openai.rs#L122-L141
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/agent/service/subagents/ChildTemplate/build
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/cli/a_cloud_fallback_of_a_local_provider_is_announced
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/llm/provider/factory/try_create_openai
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/llm/provider/openai/test_local_provider_creation
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/llm/provider/openai/test_supports_vision_detection
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/llm/provider/openai/text_arrives_before_the_response_is_complete
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/llm/provider/openai/a_printed_call_is_recovered_from_a_complete_reply
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/tests/openai_compatible_test/legacy_provider_still_retries_server_errors
    resolved_by: tree-sitter-receiver
    confidence: semantic
---

# Signature

`pub fn local(base_url: String) -> Self`

# Calls

- [build](../../../../../../functions/src/llm/agent/service/subagents/ChildTemplate/build.md)

# Called by

- [a_cloud_fallback_of_a_local_provider_is_announced](../../../../../../functions/src/cli/a_cloud_fallback_of_a_local_provider_is_announced.md)
- [try_create_openai](../../../../../../functions/src/llm/provider/factory/try_create_openai.md)
- [test_local_provider_creation](../../../../../../functions/src/llm/provider/openai/test_local_provider_creation.md)
- [test_supports_vision_detection](../../../../../../functions/src/llm/provider/openai/test_supports_vision_detection.md)
- [text_arrives_before_the_response_is_complete](../../../../../../functions/src/llm/provider/openai/text_arrives_before_the_response_is_complete.md)
- [a_printed_call_is_recovered_from_a_complete_reply](../../../../../../functions/src/llm/provider/openai/a_printed_call_is_recovered_from_a_complete_reply.md)
- [legacy_provider_still_retries_server_errors](../../../../../../functions/tests/openai_compatible_test/legacy_provider_still_retries_server_errors.md)