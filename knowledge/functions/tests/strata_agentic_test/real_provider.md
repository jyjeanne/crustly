---
type: Rust Function
title: real_provider
resource: tests/strata_agentic_test.rs#L674-L713
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/openai_compatible/normalize_legacy_base_url
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIProvider/compatible
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/tests/strata_agentic_test/ac08_model_quality_report
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn real_provider() -> Option<(Arc<OpenAIProvider>, DoctorTarget)>`

# Calls

- [normalize_legacy_base_url](../../../functions/src/llm/provider/openai_compatible/normalize_legacy_base_url.md)
- [compatible](../../../functions/src/llm/provider/openai/OpenAIProvider/compatible.md)

# Called by

- [ac08_model_quality_report](../../../functions/tests/strata_agentic_test/ac08_model_quality_report.md)