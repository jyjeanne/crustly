---
type: Rust Function
title: report_json
resource: tests/strata_agentic_test.rs#L384-L402
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/tests/strata_agentic_test/ac08_model_quality_report
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn report_json(report: &BTreeMap<String, Tally>) -> Value`

# Called by

- [ac08_model_quality_report](../../../functions/tests/strata_agentic_test/ac08_model_quality_report.md)