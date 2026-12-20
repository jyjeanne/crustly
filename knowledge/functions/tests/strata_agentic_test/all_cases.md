---
type: Rust Function
title: all_cases
resource: tests/strata_agentic_test.rs#L404-L413
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/tests/strata_agentic_test/a_scripted_model_passes_every_scenario
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_agentic_test/ac08_model_quality_report
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn all_cases() -> Vec<(Scenario, ToolProfile)>`

# Called by

- [a_scripted_model_passes_every_scenario](../../../functions/tests/strata_agentic_test/a_scripted_model_passes_every_scenario.md)
- [ac08_model_quality_report](../../../functions/tests/strata_agentic_test/ac08_model_quality_report.md)