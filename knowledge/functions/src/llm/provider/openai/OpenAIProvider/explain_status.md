---
type: Rust Method
title: explain_status
resource: src/llm/provider/openai.rs#L729-L772
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/openai_compatible/is_host_check_rejection
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/llm/provider/openai/OpenAIProvider/handle_error
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn explain_status( &self, status: u16, message: String, error_type: Option<String>, retry_after: Option<u64>, ) -> (String, Option<String>)`

# Calls

- [is_host_check_rejection](../../../../../../functions/src/llm/provider/openai_compatible/is_host_check_rejection.md)

# Called by

- [handle_error](../../../../../../functions/src/llm/provider/openai/OpenAIProvider/handle_error.md)