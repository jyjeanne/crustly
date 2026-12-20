---
type: Rust Function
title: run_with_timeout_returns_output_for_a_fast_real_command
resource: src/llm/provider/hardware_detect.rs#L683-L694
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/hardware_detect/run_with_timeout
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/tools/trait/ToolResult/success
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn run_with_timeout_returns_output_for_a_fast_real_command()`

# Calls

- [run_with_timeout](../../../../../functions/src/llm/provider/hardware_detect/run_with_timeout.md)
- [success](../../../../../functions/src/llm/tools/trait/ToolResult/success.md)