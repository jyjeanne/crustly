---
type: Rust Method
title: override_default_model
resource: src/config/mod.rs#L910-L965
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/memory/MemoryStore/find
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/config/ProviderConfigs/override_builtin_default_model
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/cli/run
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/config/model_override_targets_the_selected_provider
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/config/model_override_respects_provider_precedence
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/config/model_override_reports_when_no_provider_can_take_it
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/config/model_override_skips_disabled_providers
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/config/model_override_targets_gemini_when_it_is_the_selected_provider
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/config/model_override_skips_gemini_without_api_key
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/ac03_instance_does_not_displace_cloud_openai
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`pub fn override_default_model(&mut self, model: &str) -> Option<String>`

# Calls

- [find](../../../../functions/src/memory/MemoryStore/find.md)
- [override_builtin_default_model](../../../../functions/src/config/ProviderConfigs/override_builtin_default_model.md)

# Called by

- [run](../../../../functions/src/cli/run.md)
- [model_override_targets_the_selected_provider](../../../../functions/src/config/model_override_targets_the_selected_provider.md)
- [model_override_respects_provider_precedence](../../../../functions/src/config/model_override_respects_provider_precedence.md)
- [model_override_reports_when_no_provider_can_take_it](../../../../functions/src/config/model_override_reports_when_no_provider_can_take_it.md)
- [model_override_skips_disabled_providers](../../../../functions/src/config/model_override_skips_disabled_providers.md)
- [model_override_targets_gemini_when_it_is_the_selected_provider](../../../../functions/src/config/model_override_targets_gemini_when_it_is_the_selected_provider.md)
- [model_override_skips_gemini_without_api_key](../../../../functions/src/config/model_override_skips_gemini_without_api_key.md)
- [ac03_instance_does_not_displace_cloud_openai](../../../../functions/tests/openai_compatible_test/ac03_instance_does_not_displace_cloud_openai.md)