---
type: Rust Function
title: ac08_model_quality_report
resource: tests/strata_agentic_test.rs#L718-L751
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/tests/strata_agentic_test/real_provider
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/db/models/PlanTaskStatus/parse
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/diagnose
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/Diagnosis/to_json
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_agentic_test/run_suite
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_agentic_test/all_cases
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_agentic_test/report_json
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`async fn ac08_model_quality_report()`

# Calls

- [real_provider](../../../functions/tests/strata_agentic_test/real_provider.md)
- [parse](../../../functions/src/db/models/PlanTaskStatus/parse.md)
- [diagnose](../../../functions/src/llm/provider/openai_compatible/diagnose.md)
- [to_json](../../../functions/src/llm/provider/openai_compatible/Diagnosis/to_json.md)
- [run_suite](../../../functions/tests/strata_agentic_test/run_suite.md)
- [all_cases](../../../functions/tests/strata_agentic_test/all_cases.md)
- [report_json](../../../functions/tests/strata_agentic_test/report_json.md)