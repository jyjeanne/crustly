---
type: Rust Function
title: run_once
resource: tests/strata_agentic_test.rs#L204-L348
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/tests/strata_agentic_test/Workspace/new
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/db/Database/connect_in_memory
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/db/Database/run_migrations
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/services/ServiceContext/new
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/db/Database/pool
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/services/session/SessionService/new
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/services/session/SessionService/create_session
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_agentic_test/Scenario/name
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/llm/tools/registry/ToolRegistry/new
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/llm/tools/registry/ToolRegistry/register
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/llm/agent/service/AgentService/new
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/llm/agent/service/AgentService/with_tool_registry
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/agent/service/AgentService/with_working_directory
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/llm/agent/service/AgentService/with_auto_approve_tools
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/agent/service/AgentService/with_approval_callback
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/agent/service/AgentService/with_tool_profile
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/agent/service/AgentService/with_project_notes
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/agent/service/AgentService/with_progress_file
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/agent/service/AgentService/with_max_tool_iterations
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/agent/service/AgentService/send_message_with_tools_and_mode_streaming
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_agentic_test/Scenario/prompt
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/agent/service/AgentService/send_message_with_tools
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/memory/vector_index/VectorIndex/contains
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_agentic_test/Workspace/read
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/Diagnosis/is_ok
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/memory/code_knowledge/CodeKnowledge/exists
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/tests/strata_agentic_test/run_suite
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_agentic_test/a_model_that_tries_to_escape_is_contained
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`async fn run_once( provider: Arc<dyn Provider>, scenario: Scenario, profile: ToolProfile, ) -> Outcome`

# Calls

- [new](../../../functions/tests/strata_agentic_test/Workspace/new.md)
- [connect_in_memory](../../../functions/src/db/Database/connect_in_memory.md)
- [run_migrations](../../../functions/src/db/Database/run_migrations.md)
- [new](../../../functions/src/services/ServiceContext/new.md)
- [pool](../../../functions/src/db/Database/pool.md)
- [new](../../../functions/src/services/session/SessionService/new.md)
- [create_session](../../../functions/src/services/session/SessionService/create_session.md)
- [name](../../../functions/tests/strata_agentic_test/Scenario/name.md)
- [new](../../../functions/src/llm/tools/registry/ToolRegistry/new.md)
- [register](../../../functions/src/llm/tools/registry/ToolRegistry/register.md)
- [new](../../../functions/src/llm/agent/service/AgentService/new.md)
- [with_tool_registry](../../../functions/src/llm/agent/service/AgentService/with_tool_registry.md)
- [with_working_directory](../../../functions/src/llm/agent/service/AgentService/with_working_directory.md)
- [with_auto_approve_tools](../../../functions/src/llm/agent/service/AgentService/with_auto_approve_tools.md)
- [with_approval_callback](../../../functions/src/llm/agent/service/AgentService/with_approval_callback.md)
- [with_tool_profile](../../../functions/src/llm/agent/service/AgentService/with_tool_profile.md)
- [with_project_notes](../../../functions/src/llm/agent/service/AgentService/with_project_notes.md)
- [with_progress_file](../../../functions/src/llm/agent/service/AgentService/with_progress_file.md)
- [with_max_tool_iterations](../../../functions/src/llm/agent/service/AgentService/with_max_tool_iterations.md)
- [send_message_with_tools_and_mode_streaming](../../../functions/src/llm/agent/service/AgentService/send_message_with_tools_and_mode_streaming.md)
- [prompt](../../../functions/tests/strata_agentic_test/Scenario/prompt.md)
- [send_message_with_tools](../../../functions/src/llm/agent/service/AgentService/send_message_with_tools.md)
- [contains](../../../functions/src/memory/vector_index/VectorIndex/contains.md)
- [read](../../../functions/tests/strata_agentic_test/Workspace/read.md)
- [is_ok](../../../functions/src/llm/provider/openai_compatible/Diagnosis/is_ok.md)
- [exists](../../../functions/src/memory/code_knowledge/CodeKnowledge/exists.md)

# Called by

- [run_suite](../../../functions/tests/strata_agentic_test/run_suite.md)
- [a_model_that_tries_to_escape_is_contained](../../../functions/tests/strata_agentic_test/a_model_that_tries_to_escape_is_contained.md)