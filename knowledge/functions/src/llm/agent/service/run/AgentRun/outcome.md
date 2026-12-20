---
type: Rust Method
title: outcome
resource: src/llm/agent/service/run.rs#L317-L341
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/runtime_metrics/RuntimeMetrics/or
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/llm/agent/service/run/AgentRun/run
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn outcome(&self, response: LLMResponse, notice: Option<String>, totals: Totals) -> RunOutcome`

# Calls

- [or](../../../../../../../functions/src/llm/provider/runtime_metrics/RuntimeMetrics/or.md)

# Called by

- [run](../../../../../../../functions/src/llm/agent/service/run/AgentRun/run.md)