---
type: Rust Method
title: or
resource: src/llm/provider/runtime_metrics.rs#L160-L171
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/llm/agent/service/run/AgentRun/outcome
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/llama_cpp/build_sampler
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/ollama/OllamaProvider/overrides_for
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/qwen/QwenProvider/to_qwen_request
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/runtime_metrics/fetch
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/runtime_metrics/the_two_forms_are_combined_first_one_wins
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`pub fn or(mut self, other: RuntimeMetrics) -> Self`

# Called by

- [outcome](../../../../../../functions/src/llm/agent/service/run/AgentRun/outcome.md)
- [build_sampler](../../../../../../functions/src/llm/provider/llama_cpp/build_sampler.md)
- [overrides_for](../../../../../../functions/src/llm/provider/ollama/OllamaProvider/overrides_for.md)
- [to_qwen_request](../../../../../../functions/src/llm/provider/qwen/QwenProvider/to_qwen_request.md)
- [fetch](../../../../../../functions/src/llm/provider/runtime_metrics/fetch.md)
- [the_two_forms_are_combined_first_one_wins](../../../../../../functions/src/llm/provider/runtime_metrics/the_two_forms_are_combined_first_one_wins.md)