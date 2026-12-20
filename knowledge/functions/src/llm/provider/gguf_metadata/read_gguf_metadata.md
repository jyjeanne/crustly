---
type: Rust Function
title: read_gguf_metadata
resource: src/llm/provider/gguf_metadata.rs#L106-L110
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/tests/memory_acceptance_test/open
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/gguf_metadata/BoundedReader/new
    resolved_by: tree-sitter-receiver
    confidence: semantic
  called_by:
  - target: functions/src/llm/provider/gguf_metadata/parses_architecture_name_context_length_and_chat_template
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/gguf_metadata/missing_optional_keys_still_parses_successfully
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/gguf_metadata/clip_has_vision_encoder_true_sets_is_vision_projector
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/gguf_metadata/clip_has_vision_encoder_false_does_not_set_is_vision_projector
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/gguf_metadata/clip_has_audio_encoder_true_sets_is_audio_projector
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/gguf_metadata/neither_clip_key_present_leaves_both_projector_flags_false
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/gguf_metadata/general_file_type_maps_to_the_precise_quantization_string
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/gguf_metadata/tensor_type_mode_is_the_fallback_when_file_type_is_absent
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/gguf_metadata/tensor_type_mode_breaks_a_tensor_count_tie_deterministically
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/gguf_metadata/parameter_count_sums_across_tensor_dimensions
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/gguf_metadata/a_string_array_between_two_kv_pairs_is_skipped_correctly
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/gguf_metadata/rejects_bad_magic
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/gguf_metadata/rejects_unsupported_version
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/gguf_metadata/truncation_at_several_points_returns_none_not_a_panic
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/gguf_metadata/oversized_declared_string_length_is_rejected_before_allocating
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/gguf_metadata/oversized_declared_array_length_is_rejected
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/gguf_metadata/nested_arrays_up_to_the_depth_cap_are_skipped
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/gguf_metadata/arrays_nested_past_the_depth_cap_are_rejected_without_recursing
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/gguf_metadata/oversized_declared_kv_count_is_rejected_before_reading_any_of_them
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/gguf_metadata/nonexistent_file_returns_none
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/llama_cpp_models/list_local_models
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/llama_cpp_models/parse_ollama_manifest
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/tui/app/llama_cpp_model_header_summary_for_path
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`pub fn read_gguf_metadata(path: &Path) -> Option<GgufMetadata>`

# Calls

- [open](../../../../../functions/tests/memory_acceptance_test/open.md)
- [new](../../../../../functions/src/llm/provider/gguf_metadata/BoundedReader/new.md)

# Called by

- [parses_architecture_name_context_length_and_chat_template](../../../../../functions/src/llm/provider/gguf_metadata/parses_architecture_name_context_length_and_chat_template.md)
- [missing_optional_keys_still_parses_successfully](../../../../../functions/src/llm/provider/gguf_metadata/missing_optional_keys_still_parses_successfully.md)
- [clip_has_vision_encoder_true_sets_is_vision_projector](../../../../../functions/src/llm/provider/gguf_metadata/clip_has_vision_encoder_true_sets_is_vision_projector.md)
- [clip_has_vision_encoder_false_does_not_set_is_vision_projector](../../../../../functions/src/llm/provider/gguf_metadata/clip_has_vision_encoder_false_does_not_set_is_vision_projector.md)
- [clip_has_audio_encoder_true_sets_is_audio_projector](../../../../../functions/src/llm/provider/gguf_metadata/clip_has_audio_encoder_true_sets_is_audio_projector.md)
- [neither_clip_key_present_leaves_both_projector_flags_false](../../../../../functions/src/llm/provider/gguf_metadata/neither_clip_key_present_leaves_both_projector_flags_false.md)
- [general_file_type_maps_to_the_precise_quantization_string](../../../../../functions/src/llm/provider/gguf_metadata/general_file_type_maps_to_the_precise_quantization_string.md)
- [tensor_type_mode_is_the_fallback_when_file_type_is_absent](../../../../../functions/src/llm/provider/gguf_metadata/tensor_type_mode_is_the_fallback_when_file_type_is_absent.md)
- [tensor_type_mode_breaks_a_tensor_count_tie_deterministically](../../../../../functions/src/llm/provider/gguf_metadata/tensor_type_mode_breaks_a_tensor_count_tie_deterministically.md)
- [parameter_count_sums_across_tensor_dimensions](../../../../../functions/src/llm/provider/gguf_metadata/parameter_count_sums_across_tensor_dimensions.md)
- [a_string_array_between_two_kv_pairs_is_skipped_correctly](../../../../../functions/src/llm/provider/gguf_metadata/a_string_array_between_two_kv_pairs_is_skipped_correctly.md)
- [rejects_bad_magic](../../../../../functions/src/llm/provider/gguf_metadata/rejects_bad_magic.md)
- [rejects_unsupported_version](../../../../../functions/src/llm/provider/gguf_metadata/rejects_unsupported_version.md)
- [truncation_at_several_points_returns_none_not_a_panic](../../../../../functions/src/llm/provider/gguf_metadata/truncation_at_several_points_returns_none_not_a_panic.md)
- [oversized_declared_string_length_is_rejected_before_allocating](../../../../../functions/src/llm/provider/gguf_metadata/oversized_declared_string_length_is_rejected_before_allocating.md)
- [oversized_declared_array_length_is_rejected](../../../../../functions/src/llm/provider/gguf_metadata/oversized_declared_array_length_is_rejected.md)
- [nested_arrays_up_to_the_depth_cap_are_skipped](../../../../../functions/src/llm/provider/gguf_metadata/nested_arrays_up_to_the_depth_cap_are_skipped.md)
- [arrays_nested_past_the_depth_cap_are_rejected_without_recursing](../../../../../functions/src/llm/provider/gguf_metadata/arrays_nested_past_the_depth_cap_are_rejected_without_recursing.md)
- [oversized_declared_kv_count_is_rejected_before_reading_any_of_them](../../../../../functions/src/llm/provider/gguf_metadata/oversized_declared_kv_count_is_rejected_before_reading_any_of_them.md)
- [nonexistent_file_returns_none](../../../../../functions/src/llm/provider/gguf_metadata/nonexistent_file_returns_none.md)
- [list_local_models](../../../../../functions/src/llm/provider/llama_cpp_models/list_local_models.md)
- [parse_ollama_manifest](../../../../../functions/src/llm/provider/llama_cpp_models/parse_ollama_manifest.md)
- [llama_cpp_model_header_summary_for_path](../../../../../functions/src/tui/app/llama_cpp_model_header_summary_for_path.md)