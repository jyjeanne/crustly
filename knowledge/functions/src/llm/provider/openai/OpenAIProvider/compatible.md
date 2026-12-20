---
type: Rust Method
title: compatible
resource: src/llm/provider/openai.rs#L169-L206
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/agent/service/subagents/ChildTemplate/build
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/ContextWindow/new
    resolved_by: tree-sitter-receiver
    confidence: semantic
  called_by:
  - target: functions/src/llm/provider/factory/create_openai_compatible
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/instance_with
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/connection_refused_is_not_retried
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_agentic_test/real_provider
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_real_test/Strata/provider_with_key
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`pub fn compatible( name: &str, endpoint: reqwest::Url, api_key: Option<String>, model: String, timeouts: HttpTimeouts, local: bool, context_window: Option<u32>, ) -> Self`

# Calls

- [build](../../../../../../functions/src/llm/agent/service/subagents/ChildTemplate/build.md)
- [new](../../../../../../functions/src/llm/provider/openai_compatible/ContextWindow/new.md)

# Called by

- [create_openai_compatible](../../../../../../functions/src/llm/provider/factory/create_openai_compatible.md)
- [instance_with](../../../../../../functions/tests/openai_compatible_test/instance_with.md)
- [connection_refused_is_not_retried](../../../../../../functions/tests/openai_compatible_test/connection_refused_is_not_retried.md)
- [real_provider](../../../../../../functions/tests/strata_agentic_test/real_provider.md)
- [provider_with_key](../../../../../../functions/tests/strata_real_test/Strata/provider_with_key.md)