---
type: Rust Function
title: describe_transport_error
resource: src/llm/provider/openai_compatible.rs#L993-L1005
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/llm/provider/openai_compatible/diagnose
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/inference_probe
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/runtime_metrics/get_text
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`pub fn describe_transport_error(e: &reqwest::Error) -> String`

# Called by

- [diagnose](../../../../../functions/src/llm/provider/openai_compatible/diagnose.md)
- [inference_probe](../../../../../functions/src/llm/provider/openai_compatible/inference_probe.md)
- [get_text](../../../../../functions/src/llm/provider/runtime_metrics/get_text.md)