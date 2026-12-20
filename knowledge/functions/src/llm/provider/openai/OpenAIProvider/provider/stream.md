---
type: Rust Method
title: stream
resource: src/llm/provider/openai.rs#L914-L1029
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/openai/OpenAIProvider/recovers_printed_calls
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIProvider/to_openai_request
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIProvider/is_strict
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/retry/retry_with_backoff
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIProvider/send
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIProvider/headers
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/tests/openai_compatible_test/Reply/json
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/ollama_models/PullProgress/is_success
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIProvider/handle_error
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/llm/provider/openai/check_event_stream
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIStreamState/new
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/llm/provider/openai/OpenAIStreamState/with_strict
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIStreamState/with_recovery
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/tui/events/EventHandler/next
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIStreamState/failed
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIStreamState/on_bytes
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/agent/service/PartialReply/take
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIStreamState/finish_checked
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/llm/provider/azure/AzureOpenAIProvider/provider/stream
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/llm/provider/openai/text_arrives_before_the_response_is_complete
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/tests/openai_compatible_test/collect
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/tests/openai_compatible_test/ac05_first_text_arrives_before_completion
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/tests/openai_compatible_test/ac11_dropping_the_stream_closes_the_connection
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/tests/strata_real_test/stream_all
    resolved_by: tree-sitter-receiver
    confidence: semantic
---

# Signature

`async fn stream(&self, request: LLMRequest) -> Result<ProviderStream>`

# Calls

- [recovers_printed_calls](../../../../../../../functions/src/llm/provider/openai/OpenAIProvider/recovers_printed_calls.md)
- [to_openai_request](../../../../../../../functions/src/llm/provider/openai/OpenAIProvider/to_openai_request.md)
- [is_strict](../../../../../../../functions/src/llm/provider/openai/OpenAIProvider/is_strict.md)
- [retry_with_backoff](../../../../../../../functions/src/llm/provider/retry/retry_with_backoff.md)
- [send](../../../../../../../functions/src/llm/provider/openai/OpenAIProvider/send.md)
- [headers](../../../../../../../functions/src/llm/provider/openai/OpenAIProvider/headers.md)
- [json](../../../../../../../functions/tests/openai_compatible_test/Reply/json.md)
- [is_success](../../../../../../../functions/src/llm/provider/ollama_models/PullProgress/is_success.md)
- [handle_error](../../../../../../../functions/src/llm/provider/openai/OpenAIProvider/handle_error.md)
- [check_event_stream](../../../../../../../functions/src/llm/provider/openai/check_event_stream.md)
- [new](../../../../../../../functions/src/llm/provider/openai/OpenAIStreamState/new.md)
- [with_strict](../../../../../../../functions/src/llm/provider/openai/OpenAIStreamState/with_strict.md)
- [with_recovery](../../../../../../../functions/src/llm/provider/openai/OpenAIStreamState/with_recovery.md)
- [next](../../../../../../../functions/src/tui/events/EventHandler/next.md)
- [failed](../../../../../../../functions/src/llm/provider/openai/OpenAIStreamState/failed.md)
- [on_bytes](../../../../../../../functions/src/llm/provider/openai/OpenAIStreamState/on_bytes.md)
- [take](../../../../../../../functions/src/llm/agent/service/PartialReply/take.md)
- [finish_checked](../../../../../../../functions/src/llm/provider/openai/OpenAIStreamState/finish_checked.md)

# Called by

- [stream](../../../../../../../functions/src/llm/provider/azure/AzureOpenAIProvider/provider/stream.md)
- [text_arrives_before_the_response_is_complete](../../../../../../../functions/src/llm/provider/openai/text_arrives_before_the_response_is_complete.md)
- [collect](../../../../../../../functions/tests/openai_compatible_test/collect.md)
- [ac05_first_text_arrives_before_completion](../../../../../../../functions/tests/openai_compatible_test/ac05_first_text_arrives_before_completion.md)
- [ac11_dropping_the_stream_closes_the_connection](../../../../../../../functions/tests/openai_compatible_test/ac11_dropping_the_stream_closes_the_connection.md)
- [stream_all](../../../../../../../functions/tests/strata_real_test/stream_all.md)