---
type: Rust Method
title: read
resource: tests/strata_agentic_test.rs#L142-L144
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/llm/pdf_context/extract_pdf_text
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/deadline/drip
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/llama_cpp_models/parse_ollama_manifest
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/llama_cpp_models/download_model
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/llama_cpp_models/mock_http_server
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/llama_cpp_models/mock_resumable_http_server
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/llama_cpp_models/download_model_writes_the_file_and_reports_progress
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/llama_cpp_models/download_model_resumes_from_an_existing_partial_file
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/llama_cpp_models/download_model_verifies_checksum_across_a_resumed_download
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/llama_cpp_models/download_model_falls_back_to_a_fresh_start_when_the_server_ignores_range
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/ollama_models/mock_server
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/qwen/mock_sse_server
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/tools/doc_parser/DocParserTool/parse_pdf
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/tools/ssrf_guard/checked_redirect_policy_blocks_redirect_to_blocked_address
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/memory/embed/mock_server
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/tui/events/read_terminal_events
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/memory_acceptance_test/a_secret_never_reaches_the_database_file_or_its_wal
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/serve
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_agentic_test/run_once
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn read(&self, name: &str) -> Option<String>`

# Called by

- [extract_pdf_text](../../../../functions/src/llm/pdf_context/extract_pdf_text.md)
- [drip](../../../../functions/src/llm/provider/deadline/drip.md)
- [parse_ollama_manifest](../../../../functions/src/llm/provider/llama_cpp_models/parse_ollama_manifest.md)
- [download_model](../../../../functions/src/llm/provider/llama_cpp_models/download_model.md)
- [mock_http_server](../../../../functions/src/llm/provider/llama_cpp_models/mock_http_server.md)
- [mock_resumable_http_server](../../../../functions/src/llm/provider/llama_cpp_models/mock_resumable_http_server.md)
- [download_model_writes_the_file_and_reports_progress](../../../../functions/src/llm/provider/llama_cpp_models/download_model_writes_the_file_and_reports_progress.md)
- [download_model_resumes_from_an_existing_partial_file](../../../../functions/src/llm/provider/llama_cpp_models/download_model_resumes_from_an_existing_partial_file.md)
- [download_model_verifies_checksum_across_a_resumed_download](../../../../functions/src/llm/provider/llama_cpp_models/download_model_verifies_checksum_across_a_resumed_download.md)
- [download_model_falls_back_to_a_fresh_start_when_the_server_ignores_range](../../../../functions/src/llm/provider/llama_cpp_models/download_model_falls_back_to_a_fresh_start_when_the_server_ignores_range.md)
- [mock_server](../../../../functions/src/llm/provider/ollama_models/mock_server.md)
- [mock_sse_server](../../../../functions/src/llm/provider/qwen/mock_sse_server.md)
- [parse_pdf](../../../../functions/src/llm/tools/doc_parser/DocParserTool/parse_pdf.md)
- [checked_redirect_policy_blocks_redirect_to_blocked_address](../../../../functions/src/llm/tools/ssrf_guard/checked_redirect_policy_blocks_redirect_to_blocked_address.md)
- [mock_server](../../../../functions/src/memory/embed/mock_server.md)
- [read_terminal_events](../../../../functions/src/tui/events/read_terminal_events.md)
- [a_secret_never_reaches_the_database_file_or_its_wal](../../../../functions/tests/memory_acceptance_test/a_secret_never_reaches_the_database_file_or_its_wal.md)
- [serve](../../../../functions/tests/openai_compatible_test/serve.md)
- [run_once](../../../../functions/tests/strata_agentic_test/run_once.md)