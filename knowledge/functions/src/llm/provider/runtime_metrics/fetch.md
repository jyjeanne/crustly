---
type: Rust Function
title: fetch
resource: src/llm/provider/runtime_metrics.rs#L247-L270
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/agent/service/subagents/ChildTemplate/build
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/root_url
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/runtime_metrics/RuntimeMetrics/from_json
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/runtime_metrics/RuntimeMetrics/from_prometheus
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/runtime_metrics/get_text
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/runtime_metrics/RuntimeMetrics/or
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/cli/cmd_openai_compatible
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
  - target: functions/tests/strata_real_test/rs02_discovery
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`pub async fn fetch( endpoint: &Url, api_key: Option<&str>, timeout: Duration, ) -> Result<RuntimeMetrics, MetricsUnavailable>`

# Calls

- [build](../../../../../functions/src/llm/agent/service/subagents/ChildTemplate/build.md)
- [root_url](../../../../../functions/src/llm/provider/openai_compatible/root_url.md)
- [from_json](../../../../../functions/src/llm/provider/runtime_metrics/RuntimeMetrics/from_json.md)
- [from_prometheus](../../../../../functions/src/llm/provider/runtime_metrics/RuntimeMetrics/from_prometheus.md)
- [get_text](../../../../../functions/src/llm/provider/runtime_metrics/get_text.md)
- [or](../../../../../functions/src/llm/provider/runtime_metrics/RuntimeMetrics/or.md)

# Called by

- [cmd_openai_compatible](../../../../../functions/src/cli/cmd_openai_compatible.md)
- [ut12_json_metrics_are_read_and_missing_ones_stay_unknown](../../../../../functions/tests/openai_compatible_test/ut12_json_metrics_are_read_and_missing_ones_stay_unknown.md)
- [ut12_prometheus_metrics_are_read](../../../../../functions/tests/openai_compatible_test/ut12_prometheus_metrics_are_read.md)
- [ac20_a_metrics_failure_never_reaches_inference](../../../../../functions/tests/openai_compatible_test/ac20_a_metrics_failure_never_reaches_inference.md)
- [rs02_discovery](../../../../../functions/tests/strata_real_test/rs02_discovery.md)