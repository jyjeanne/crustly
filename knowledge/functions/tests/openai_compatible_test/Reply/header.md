---
type: Rust Method
title: header
resource: tests/openai_compatible_test.rs#L62-L65
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/llm/provider/llama_cpp_models/download_model
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/runtime_metrics/get_text
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/ac05_streaming_reply_is_decoded_incrementally
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/ac10_ac12_status_mapping_without_retry
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/redirects_are_not_followed
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_real_test/rs14_host_check_and_overflow_bodies
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn header(mut self, name: &str, value: &str) -> Self`

# Called by

- [download_model](../../../../functions/src/llm/provider/llama_cpp_models/download_model.md)
- [get_text](../../../../functions/src/llm/provider/runtime_metrics/get_text.md)
- [ac05_streaming_reply_is_decoded_incrementally](../../../../functions/tests/openai_compatible_test/ac05_streaming_reply_is_decoded_incrementally.md)
- [ac10_ac12_status_mapping_without_retry](../../../../functions/tests/openai_compatible_test/ac10_ac12_status_mapping_without_retry.md)
- [redirects_are_not_followed](../../../../functions/tests/openai_compatible_test/redirects_are_not_followed.md)
- [rs14_host_check_and_overflow_bodies](../../../../functions/tests/strata_real_test/rs14_host_check_and_overflow_bodies.md)