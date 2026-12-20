---
type: Rust Function
title: test_retry_success_after_retries
resource: src/llm/provider/retry.rs#L293-L320
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/retry/RetryConfig/new
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/llm/provider/retry/retry_with_backoff
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/Diagnosis/is_ok
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`async fn test_retry_success_after_retries()`

# Calls

- [new](../../../../../functions/src/llm/provider/retry/RetryConfig/new.md)
- [retry_with_backoff](../../../../../functions/src/llm/provider/retry/retry_with_backoff.md)
- [is_ok](../../../../../functions/src/llm/provider/openai_compatible/Diagnosis/is_ok.md)