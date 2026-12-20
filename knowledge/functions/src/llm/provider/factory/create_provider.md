---
type: Rust Function
title: create_provider
resource: src/llm/provider/factory.rs#L166-L216
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/factory/create_named_provider
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/tui/error/ErrorInfo/with_context
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/memory/MemoryStore/find
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/factory/create_openai_compatible
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/factory/try_create_qwen
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/factory/try_create_openai
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/factory/try_create_gemini
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/factory/try_create_azure
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/factory/create_anthropic
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/cli/cmd_memory
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/cli/cmd_chat
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/cli/cmd_run
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/factory/test_create_provider_with_anthropic
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/factory/test_create_provider_with_openai
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/factory/test_create_provider_with_azure
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/factory/test_disabled_azure_falls_through_to_anthropic
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/factory/test_create_provider_with_gemini
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/factory/test_create_provider_with_gemini_custom_base_url_and_model
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/factory/gemini_without_api_key_falls_through_to_anthropic
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/factory/disabled_gemini_is_skipped_in_favour_of_the_next_provider
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/factory/disabled_openai_is_skipped_in_favour_of_the_next_provider
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/factory/disabled_qwen_is_skipped_in_favour_of_the_next_provider
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/factory/disabled_llama_cpp_is_skipped_in_favour_of_the_next_provider
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/factory/absent_llama_cpp_config_does_not_affect_resolution
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/factory/disabled_anthropic_fallback_fails_with_a_clear_message
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/factory/test_create_provider_with_qwen
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/factory/test_create_provider_no_credentials
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/ac01_legacy_v1_base_url_reaches_chat_completions_with_its_key
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/ac03_instance_does_not_displace_cloud_openai
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`pub fn create_provider(config: &Config) -> Result<Arc<dyn Provider>>`

# Calls

- [create_named_provider](../../../../../functions/src/llm/provider/factory/create_named_provider.md)
- [with_context](../../../../../functions/src/tui/error/ErrorInfo/with_context.md)
- [find](../../../../../functions/src/memory/MemoryStore/find.md)
- [create_openai_compatible](../../../../../functions/src/llm/provider/factory/create_openai_compatible.md)
- [try_create_qwen](../../../../../functions/src/llm/provider/factory/try_create_qwen.md)
- [try_create_openai](../../../../../functions/src/llm/provider/factory/try_create_openai.md)
- [try_create_gemini](../../../../../functions/src/llm/provider/factory/try_create_gemini.md)
- [try_create_azure](../../../../../functions/src/llm/provider/factory/try_create_azure.md)
- [create_anthropic](../../../../../functions/src/llm/provider/factory/create_anthropic.md)

# Called by

- [cmd_memory](../../../../../functions/src/cli/cmd_memory.md)
- [cmd_chat](../../../../../functions/src/cli/cmd_chat.md)
- [cmd_run](../../../../../functions/src/cli/cmd_run.md)
- [test_create_provider_with_anthropic](../../../../../functions/src/llm/provider/factory/test_create_provider_with_anthropic.md)
- [test_create_provider_with_openai](../../../../../functions/src/llm/provider/factory/test_create_provider_with_openai.md)
- [test_create_provider_with_azure](../../../../../functions/src/llm/provider/factory/test_create_provider_with_azure.md)
- [test_disabled_azure_falls_through_to_anthropic](../../../../../functions/src/llm/provider/factory/test_disabled_azure_falls_through_to_anthropic.md)
- [test_create_provider_with_gemini](../../../../../functions/src/llm/provider/factory/test_create_provider_with_gemini.md)
- [test_create_provider_with_gemini_custom_base_url_and_model](../../../../../functions/src/llm/provider/factory/test_create_provider_with_gemini_custom_base_url_and_model.md)
- [gemini_without_api_key_falls_through_to_anthropic](../../../../../functions/src/llm/provider/factory/gemini_without_api_key_falls_through_to_anthropic.md)
- [disabled_gemini_is_skipped_in_favour_of_the_next_provider](../../../../../functions/src/llm/provider/factory/disabled_gemini_is_skipped_in_favour_of_the_next_provider.md)
- [disabled_openai_is_skipped_in_favour_of_the_next_provider](../../../../../functions/src/llm/provider/factory/disabled_openai_is_skipped_in_favour_of_the_next_provider.md)
- [disabled_qwen_is_skipped_in_favour_of_the_next_provider](../../../../../functions/src/llm/provider/factory/disabled_qwen_is_skipped_in_favour_of_the_next_provider.md)
- [disabled_llama_cpp_is_skipped_in_favour_of_the_next_provider](../../../../../functions/src/llm/provider/factory/disabled_llama_cpp_is_skipped_in_favour_of_the_next_provider.md)
- [absent_llama_cpp_config_does_not_affect_resolution](../../../../../functions/src/llm/provider/factory/absent_llama_cpp_config_does_not_affect_resolution.md)
- [disabled_anthropic_fallback_fails_with_a_clear_message](../../../../../functions/src/llm/provider/factory/disabled_anthropic_fallback_fails_with_a_clear_message.md)
- [test_create_provider_with_qwen](../../../../../functions/src/llm/provider/factory/test_create_provider_with_qwen.md)
- [test_create_provider_no_credentials](../../../../../functions/src/llm/provider/factory/test_create_provider_no_credentials.md)
- [ac01_legacy_v1_base_url_reaches_chat_completions_with_its_key](../../../../../functions/tests/openai_compatible_test/ac01_legacy_v1_base_url_reaches_chat_completions_with_its_key.md)
- [ac03_instance_does_not_displace_cloud_openai](../../../../../functions/tests/openai_compatible_test/ac03_instance_does_not_displace_cloud_openai.md)