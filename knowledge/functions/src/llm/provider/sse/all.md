---
type: Rust Function
title: all
resource: src/llm/provider/sse.rs#L143-L150
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/sse/SseDecoder/feed
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/sse/SseDecoder/finish
    resolved_by: tree-sitter-receiver
    confidence: semantic
  called_by:
  - target: functions/src/llm/provider/sse/invalid_utf8_is_an_error_when_strict_and_replaced_when_lossy
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/sse/single_event
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/sse/several_events_in_one_chunk
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/sse/multibyte_utf8_split_across_chunks
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/sse/crlf_and_lf_line_endings
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/sse/multiple_data_lines_are_joined
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/sse/data_without_a_space_after_the_colon
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/sse/comments_and_other_fields_produce_no_event
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/sse/last_event_without_blank_line_is_flushed_at_eof
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/sse/empty_stream_has_no_items
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/sse/truncated_multibyte_character_at_eof_is_an_error_when_strict
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn all(decoder: &mut SseDecoder, chunks: &[&[u8]]) -> Vec<SseItem>`

# Calls

- [feed](../../../../../functions/src/llm/provider/sse/SseDecoder/feed.md)
- [finish](../../../../../functions/src/llm/provider/sse/SseDecoder/finish.md)

# Called by

- [invalid_utf8_is_an_error_when_strict_and_replaced_when_lossy](../../../../../functions/src/llm/provider/sse/invalid_utf8_is_an_error_when_strict_and_replaced_when_lossy.md)
- [single_event](../../../../../functions/src/llm/provider/sse/single_event.md)
- [several_events_in_one_chunk](../../../../../functions/src/llm/provider/sse/several_events_in_one_chunk.md)
- [multibyte_utf8_split_across_chunks](../../../../../functions/src/llm/provider/sse/multibyte_utf8_split_across_chunks.md)
- [crlf_and_lf_line_endings](../../../../../functions/src/llm/provider/sse/crlf_and_lf_line_endings.md)
- [multiple_data_lines_are_joined](../../../../../functions/src/llm/provider/sse/multiple_data_lines_are_joined.md)
- [data_without_a_space_after_the_colon](../../../../../functions/src/llm/provider/sse/data_without_a_space_after_the_colon.md)
- [comments_and_other_fields_produce_no_event](../../../../../functions/src/llm/provider/sse/comments_and_other_fields_produce_no_event.md)
- [last_event_without_blank_line_is_flushed_at_eof](../../../../../functions/src/llm/provider/sse/last_event_without_blank_line_is_flushed_at_eof.md)
- [empty_stream_has_no_items](../../../../../functions/src/llm/provider/sse/empty_stream_has_no_items.md)
- [truncated_multibyte_character_at_eof_is_an_error_when_strict](../../../../../functions/src/llm/provider/sse/truncated_multibyte_character_at_eof_is_an_error_when_strict.md)