---
type: Rust Method
title: execute
resource: src/llm/tools/web_search.rs#L129-L225
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/agent/service/subagents/ChildTemplate/build
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIProvider/send
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/memory/code_knowledge/CodeKnowledge/status
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/ollama_models/PullProgress/is_success
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/tools/trait/ToolResult/error
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/tests/openai_compatible_test/Reply/json
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/tools/trait/ToolResult/success
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/memory/vector/encode
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`async fn execute(&self, input: Value, _context: &ToolExecutionContext) -> Result<ToolResult>`

# Calls

- [build](../../../../../../../functions/src/llm/agent/service/subagents/ChildTemplate/build.md)
- [send](../../../../../../../functions/src/llm/provider/openai/OpenAIProvider/send.md)
- [status](../../../../../../../functions/src/memory/code_knowledge/CodeKnowledge/status.md)
- [is_success](../../../../../../../functions/src/llm/provider/ollama_models/PullProgress/is_success.md)
- [error](../../../../../../../functions/src/llm/tools/trait/ToolResult/error.md)
- [json](../../../../../../../functions/tests/openai_compatible_test/Reply/json.md)
- [success](../../../../../../../functions/src/llm/tools/trait/ToolResult/success.md)
- [encode](../../../../../../../functions/src/memory/vector/encode.md)