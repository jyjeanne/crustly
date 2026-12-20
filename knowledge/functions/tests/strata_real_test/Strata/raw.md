---
type: Rust Method
title: raw
resource: tests/strata_real_test.rs#L128-L140
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/agent/service/subagents/ChildTemplate/build
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/Reply/json
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/tests/strata_real_test/rs10_done_and_eof
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_real_test/rs11_keep_alive_format
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_real_test/rs12_timings_names
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_real_test/rs13_tool_choice
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_real_test/rs14_host_check_and_overflow_bodies
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn raw(&self, body: &Value) -> reqwest::RequestBuilder`

# Calls

- [build](../../../../functions/src/llm/agent/service/subagents/ChildTemplate/build.md)
- [json](../../../../functions/tests/openai_compatible_test/Reply/json.md)

# Called by

- [rs10_done_and_eof](../../../../functions/tests/strata_real_test/rs10_done_and_eof.md)
- [rs11_keep_alive_format](../../../../functions/tests/strata_real_test/rs11_keep_alive_format.md)
- [rs12_timings_names](../../../../functions/tests/strata_real_test/rs12_timings_names.md)
- [rs13_tool_choice](../../../../functions/tests/strata_real_test/rs13_tool_choice.md)
- [rs14_host_check_and_overflow_bodies](../../../../functions/tests/strata_real_test/rs14_host_check_and_overflow_bodies.md)