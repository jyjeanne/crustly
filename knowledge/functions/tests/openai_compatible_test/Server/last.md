---
type: Rust Method
title: last
resource: tests/openai_compatible_test.rs#L87-L94
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/llm/provider/gemini/test_parse_gemini_sse_text_response
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/services/message/MessageService/get_last_message
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/tui/app/App/show_stored_incomplete_reply
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/ac04_bearer_header_only_with_a_key
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/ac14_request_carries_no_strata_fields
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/ac01_legacy_v1_base_url_reaches_chat_completions_with_its_key
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/ac05_streaming_reply_is_decoded_incrementally
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/eof_after_finish_reason_is_complete
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn last(&self) -> Recorded`

# Called by

- [test_parse_gemini_sse_text_response](../../../../functions/src/llm/provider/gemini/test_parse_gemini_sse_text_response.md)
- [get_last_message](../../../../functions/src/services/message/MessageService/get_last_message.md)
- [show_stored_incomplete_reply](../../../../functions/src/tui/app/App/show_stored_incomplete_reply.md)
- [ac04_bearer_header_only_with_a_key](../../../../functions/tests/openai_compatible_test/ac04_bearer_header_only_with_a_key.md)
- [ac14_request_carries_no_strata_fields](../../../../functions/tests/openai_compatible_test/ac14_request_carries_no_strata_fields.md)
- [ac01_legacy_v1_base_url_reaches_chat_completions_with_its_key](../../../../functions/tests/openai_compatible_test/ac01_legacy_v1_base_url_reaches_chat_completions_with_its_key.md)
- [ac05_streaming_reply_is_decoded_incrementally](../../../../functions/tests/openai_compatible_test/ac05_streaming_reply_is_decoded_incrementally.md)
- [eof_after_finish_reason_is_complete](../../../../functions/tests/openai_compatible_test/eof_after_finish_reason_is_complete.md)