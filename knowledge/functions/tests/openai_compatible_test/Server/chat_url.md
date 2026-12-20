---
type: Rust Method
title: chat_url
resource: tests/openai_compatible_test.rs#L83-L85
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/tests/openai_compatible_test/instance_with
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/ut12_json_metrics_are_read_and_missing_ones_stay_unknown
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/ut12_prometheus_metrics_are_read
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/ac20_a_metrics_failure_never_reaches_inference
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn chat_url(&self) -> reqwest::Url`

# Called by

- [instance_with](../../../../functions/tests/openai_compatible_test/instance_with.md)
- [ut12_json_metrics_are_read_and_missing_ones_stay_unknown](../../../../functions/tests/openai_compatible_test/ut12_json_metrics_are_read_and_missing_ones_stay_unknown.md)
- [ut12_prometheus_metrics_are_read](../../../../functions/tests/openai_compatible_test/ut12_prometheus_metrics_are_read.md)
- [ac20_a_metrics_failure_never_reaches_inference](../../../../functions/tests/openai_compatible_test/ac20_a_metrics_failure_never_reaches_inference.md)