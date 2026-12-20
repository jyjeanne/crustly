---
type: Rust Module
title: sse
resource: src/llm/provider/sse.rs#L1-L263
generated:
  by: okf-rs/0.8.0
relationships:
  imports:
  - target: external/super
    resolved_by: tree-sitter
    confidence: exact
  member_of:
  - target: packages/crustly
    resolved_by: tree-sitter
    confidence: exact
---

# Contains

- [SseItem](../../../../classes/src/llm/provider/sse/SseItem.md)
- [SseDecoder](../../../../classes/src/llm/provider/sse/SseDecoder.md)
- [lossy](../../../../functions/src/llm/provider/sse/SseDecoder/lossy.md)
- [strict](../../../../functions/src/llm/provider/sse/SseDecoder/strict.md)
- [feed](../../../../functions/src/llm/provider/sse/SseDecoder/feed.md)
- [finish](../../../../functions/src/llm/provider/sse/SseDecoder/finish.md)
- [on_line](../../../../functions/src/llm/provider/sse/SseDecoder/on_line.md)
- [data](../../../../functions/src/llm/provider/sse/data.md)
- [all](../../../../functions/src/llm/provider/sse/all.md)
- [single_event](../../../../functions/src/llm/provider/sse/single_event.md)
- [several_events_in_one_chunk](../../../../functions/src/llm/provider/sse/several_events_in_one_chunk.md)
- [one_event_split_across_chunks](../../../../functions/src/llm/provider/sse/one_event_split_across_chunks.md)
- [multibyte_utf8_split_across_chunks](../../../../functions/src/llm/provider/sse/multibyte_utf8_split_across_chunks.md)
- [crlf_and_lf_line_endings](../../../../functions/src/llm/provider/sse/crlf_and_lf_line_endings.md)
- [multiple_data_lines_are_joined](../../../../functions/src/llm/provider/sse/multiple_data_lines_are_joined.md)
- [data_without_a_space_after_the_colon](../../../../functions/src/llm/provider/sse/data_without_a_space_after_the_colon.md)
- [comments_and_other_fields_produce_no_event](../../../../functions/src/llm/provider/sse/comments_and_other_fields_produce_no_event.md)
- [last_event_without_blank_line_is_flushed_at_eof](../../../../functions/src/llm/provider/sse/last_event_without_blank_line_is_flushed_at_eof.md)
- [empty_stream_has_no_items](../../../../functions/src/llm/provider/sse/empty_stream_has_no_items.md)
- [invalid_utf8_is_an_error_when_strict_and_replaced_when_lossy](../../../../functions/src/llm/provider/sse/invalid_utf8_is_an_error_when_strict_and_replaced_when_lossy.md)
- [truncated_multibyte_character_at_eof_is_an_error_when_strict](../../../../functions/src/llm/provider/sse/truncated_multibyte_character_at_eof_is_an_error_when_strict.md)

# Imports

- `super::*`

# Member of

- [crustly](../../../../packages/crustly.md)