---
type: Rust Function
title: create_named_provider
resource: src/llm/provider/factory.rs#L224-L255
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/factory/create_openai_compatible
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/factory/create_anthropic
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
  - target: functions/src/llm/provider/factory/try_create_qwen
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/tui/error/ErrorInfo/with_context
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/cli/configure_agent
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/factory/create_provider
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/factory/named_providers_must_be_known_and_configured
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/ac03_instance_does_not_displace_cloud_openai
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/invalid_instance_configuration_is_refused
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`pub fn create_named_provider(config: &Config, name: &str) -> Result<Arc<dyn Provider>>`

# Calls

- [create_openai_compatible](../../../../../functions/src/llm/provider/factory/create_openai_compatible.md)
- [create_anthropic](../../../../../functions/src/llm/provider/factory/create_anthropic.md)
- [try_create_openai](../../../../../functions/src/llm/provider/factory/try_create_openai.md)
- [try_create_gemini](../../../../../functions/src/llm/provider/factory/try_create_gemini.md)
- [try_create_azure](../../../../../functions/src/llm/provider/factory/try_create_azure.md)
- [try_create_qwen](../../../../../functions/src/llm/provider/factory/try_create_qwen.md)
- [with_context](../../../../../functions/src/tui/error/ErrorInfo/with_context.md)

# Called by

- [configure_agent](../../../../../functions/src/cli/configure_agent.md)
- [create_provider](../../../../../functions/src/llm/provider/factory/create_provider.md)
- [named_providers_must_be_known_and_configured](../../../../../functions/src/llm/provider/factory/named_providers_must_be_known_and_configured.md)
- [ac03_instance_does_not_displace_cloud_openai](../../../../../functions/tests/openai_compatible_test/ac03_instance_does_not_displace_cloud_openai.md)
- [invalid_instance_configuration_is_refused](../../../../../functions/tests/openai_compatible_test/invalid_instance_configuration_is_refused.md)