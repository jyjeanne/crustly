---
type: Rust Function
title: normalize_chat_endpoint
resource: src/llm/provider/openai_compatible.rs#L57-L86
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/openai_compatible/collapse_slashes
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/cli/cmd_openai_compatible
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/config/openai_compatible/OpenAICompatibleConfig/validate
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/factory/create_openai_compatible
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/n
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/related_urls
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/target
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`pub fn normalize_chat_endpoint(input: &str) -> Result<Url, EndpointError>`

# Calls

- [collapse_slashes](../../../../../functions/src/llm/provider/openai_compatible/collapse_slashes.md)

# Called by

- [cmd_openai_compatible](../../../../../functions/src/cli/cmd_openai_compatible.md)
- [validate](../../../../../functions/src/config/openai_compatible/OpenAICompatibleConfig/validate.md)
- [create_openai_compatible](../../../../../functions/src/llm/provider/factory/create_openai_compatible.md)
- [n](../../../../../functions/src/llm/provider/openai_compatible/n.md)
- [related_urls](../../../../../functions/src/llm/provider/openai_compatible/related_urls.md)
- [target](../../../../../functions/tests/openai_compatible_test/target.md)