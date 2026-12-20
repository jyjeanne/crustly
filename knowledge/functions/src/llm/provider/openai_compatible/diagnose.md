---
type: Rust Function
title: diagnose
resource: src/llm/provider/openai_compatible.rs#L813-L957
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/agent/service/subagents/ChildTemplate/build
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/exposure_warnings
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/models_url
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIProvider/send
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/describe_transport_error
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/memory/code_knowledge/CodeKnowledge/status
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/gemini/GeminiPart/text
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/loaded_model_from_models
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/sanitize_server_message
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/error_message_from_body
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/is_host_check_rejection
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/get_json
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/root_url
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/context_from_props
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/server_version_from_props
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/capability/Capabilities/detect_from_props
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/inference_probe
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/capability/Cap/merge
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/cli/cmd_openai_compatible
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/ac17_connection_diagnostic
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/doctor_output_never_contains_the_key
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/doctor_spares_a_sleeping_server_and_reports_a_fingerprint
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/ut11_doctor_reports_template_capabilities_with_provenance
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_agentic_test/ac08_model_quality_report
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_real_test/rs01_connection
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_real_test/rs02_discovery
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_real_test/rs07_authentication
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_real_test/rs08_host_check_per_topology
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_real_test/rs14_host_check_and_overflow_bodies
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`pub async fn diagnose(target: &DoctorTarget, run_inference: bool) -> Diagnosis`

# Calls

- [build](../../../../../functions/src/llm/agent/service/subagents/ChildTemplate/build.md)
- [exposure_warnings](../../../../../functions/src/llm/provider/openai_compatible/exposure_warnings.md)
- [models_url](../../../../../functions/src/llm/provider/openai_compatible/models_url.md)
- [send](../../../../../functions/src/llm/provider/openai/OpenAIProvider/send.md)
- [describe_transport_error](../../../../../functions/src/llm/provider/openai_compatible/describe_transport_error.md)
- [status](../../../../../functions/src/memory/code_knowledge/CodeKnowledge/status.md)
- [text](../../../../../functions/src/llm/provider/gemini/GeminiPart/text.md)
- [loaded_model_from_models](../../../../../functions/src/llm/provider/openai_compatible/loaded_model_from_models.md)
- [sanitize_server_message](../../../../../functions/src/llm/provider/openai_compatible/sanitize_server_message.md)
- [error_message_from_body](../../../../../functions/src/llm/provider/openai_compatible/error_message_from_body.md)
- [is_host_check_rejection](../../../../../functions/src/llm/provider/openai_compatible/is_host_check_rejection.md)
- [get_json](../../../../../functions/src/llm/provider/openai_compatible/get_json.md)
- [root_url](../../../../../functions/src/llm/provider/openai_compatible/root_url.md)
- [context_from_props](../../../../../functions/src/llm/provider/openai_compatible/context_from_props.md)
- [server_version_from_props](../../../../../functions/src/llm/provider/openai_compatible/server_version_from_props.md)
- [detect_from_props](../../../../../functions/src/llm/provider/capability/Capabilities/detect_from_props.md)
- [inference_probe](../../../../../functions/src/llm/provider/openai_compatible/inference_probe.md)
- [merge](../../../../../functions/src/llm/provider/capability/Cap/merge.md)

# Called by

- [cmd_openai_compatible](../../../../../functions/src/cli/cmd_openai_compatible.md)
- [ac17_connection_diagnostic](../../../../../functions/tests/openai_compatible_test/ac17_connection_diagnostic.md)
- [doctor_output_never_contains_the_key](../../../../../functions/tests/openai_compatible_test/doctor_output_never_contains_the_key.md)
- [doctor_spares_a_sleeping_server_and_reports_a_fingerprint](../../../../../functions/tests/openai_compatible_test/doctor_spares_a_sleeping_server_and_reports_a_fingerprint.md)
- [ut11_doctor_reports_template_capabilities_with_provenance](../../../../../functions/tests/openai_compatible_test/ut11_doctor_reports_template_capabilities_with_provenance.md)
- [ac08_model_quality_report](../../../../../functions/tests/strata_agentic_test/ac08_model_quality_report.md)
- [rs01_connection](../../../../../functions/tests/strata_real_test/rs01_connection.md)
- [rs02_discovery](../../../../../functions/tests/strata_real_test/rs02_discovery.md)
- [rs07_authentication](../../../../../functions/tests/strata_real_test/rs07_authentication.md)
- [rs08_host_check_per_topology](../../../../../functions/tests/strata_real_test/rs08_host_check_per_topology.md)
- [rs14_host_check_and_overflow_bodies](../../../../../functions/tests/strata_real_test/rs14_host_check_and_overflow_bodies.md)