---
type: Rust Function
title: run_suite
resource: tests/strata_agentic_test.rs#L358-L382
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/tests/strata_agentic_test/run_once
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/agent/service/PartialReply/take
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/tests/strata_agentic_test/a_scripted_model_passes_every_scenario
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_agentic_test/ac08_model_quality_report
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`async fn run_suite( provider: Arc<dyn Provider>, runs: usize, cases: &[(Scenario, ToolProfile)], ) -> BTreeMap<String, Tally>`

# Calls

- [run_once](../../../functions/tests/strata_agentic_test/run_once.md)
- [take](../../../functions/src/llm/agent/service/PartialReply/take.md)

# Called by

- [a_scripted_model_passes_every_scenario](../../../functions/tests/strata_agentic_test/a_scripted_model_passes_every_scenario.md)
- [ac08_model_quality_report](../../../functions/tests/strata_agentic_test/ac08_model_quality_report.md)