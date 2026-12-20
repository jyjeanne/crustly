---
type: Rust Method
title: flush
resource: src/config/credentials.rs#L438-L440
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/cli/confirm
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/cli/cmd_db
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/cli/cmd_ollama
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/cli/cmd_llama_cpp
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/llama_cpp_models/download_model
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/test_support/held_response_server
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/tools/ask_user/AskUserTool/tool/execute
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/tools/doc_parser/context_with_file
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/tools/read/test_read_file
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/tools/read/test_read_file_line_range
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/tools/read/test_read_file_accepts_file_path_alias
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/logging/debug_log_files_are_findable_by_the_readers
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/mcp/client/send_request_skips_a_notification_and_matches_the_response_for_its_own_id
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/serve
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn flush(&mut self) -> std::io::Result<()>`

# Called by

- [confirm](../../../../../../functions/src/cli/confirm.md)
- [cmd_db](../../../../../../functions/src/cli/cmd_db.md)
- [cmd_ollama](../../../../../../functions/src/cli/cmd_ollama.md)
- [cmd_llama_cpp](../../../../../../functions/src/cli/cmd_llama_cpp.md)
- [download_model](../../../../../../functions/src/llm/provider/llama_cpp_models/download_model.md)
- [held_response_server](../../../../../../functions/src/llm/provider/test_support/held_response_server.md)
- [execute](../../../../../../functions/src/llm/tools/ask_user/AskUserTool/tool/execute.md)
- [context_with_file](../../../../../../functions/src/llm/tools/doc_parser/context_with_file.md)
- [test_read_file](../../../../../../functions/src/llm/tools/read/test_read_file.md)
- [test_read_file_line_range](../../../../../../functions/src/llm/tools/read/test_read_file_line_range.md)
- [test_read_file_accepts_file_path_alias](../../../../../../functions/src/llm/tools/read/test_read_file_accepts_file_path_alias.md)
- [debug_log_files_are_findable_by_the_readers](../../../../../../functions/src/logging/debug_log_files_are_findable_by_the_readers.md)
- [send_request_skips_a_notification_and_matches_the_response_for_its_own_id](../../../../../../functions/src/mcp/client/send_request_skips_a_notification_and_matches_the_response_for_its_own_id.md)
- [serve](../../../../../../functions/tests/openai_compatible_test/serve.md)