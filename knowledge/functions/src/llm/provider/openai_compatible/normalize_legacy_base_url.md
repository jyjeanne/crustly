---
type: Rust Function
title: normalize_legacy_base_url
resource: src/llm/provider/openai_compatible.rs#L93-L110
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/llm/provider/factory/try_create_openai
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/legacy_base_url_is_fixed_only_in_the_v1_and_host_forms
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_agentic_test/real_provider
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_real_test/strata
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`pub fn normalize_legacy_base_url(input: &str) -> String`

# Called by

- [try_create_openai](../../../../../functions/src/llm/provider/factory/try_create_openai.md)
- [legacy_base_url_is_fixed_only_in_the_v1_and_host_forms](../../../../../functions/src/llm/provider/openai_compatible/legacy_base_url_is_fixed_only_in_the_v1_and_host_forms.md)
- [real_provider](../../../../../functions/tests/strata_agentic_test/real_provider.md)
- [strata](../../../../../functions/tests/strata_real_test/strata.md)