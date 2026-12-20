---
type: Rust Module
title: strata_agentic_test
resource: tests/strata_agentic_test.rs#L1-L751
generated:
  by: okf-rs/0.8.0
relationships:
  imports:
  - target: external/async-trait-async-trait
    resolved_by: tree-sitter
    confidence: exact
  - target: external/crustly-config-toolprofile
    resolved_by: tree-sitter
    confidence: exact
  - target: external/crustly-db-database
    resolved_by: tree-sitter
    confidence: exact
  - target: external/crustly-llm-agent-agenterror-agentservice-approvalcallback-toolapprovalinfo
    resolved_by: tree-sitter
    confidence: exact
  - target: external/crustly-llm-provider-openai-compatible-self-as-oc-doctortarget-httptimeouts
    resolved_by: tree-sitter
    confidence: exact
  - target: external/crustly-llm-provider-contentblock-contentdelta-llmrequest-llmresponse-openaiprovider-provider-providerstream-role-stopreason-streamevent-streammessage-tokenusage
    resolved_by: tree-sitter
    confidence: exact
  - target: external/crustly-llm-tools-edit-edittool-read-readtool-registry-toolregistry-write-writetool-tool-toolcapability-toolexecutioncontext-toolresult
    resolved_by: tree-sitter
    confidence: exact
  - target: external/crustly-services-servicecontext-sessionservice
    resolved_by: tree-sitter
    confidence: exact
  - target: external/serde-json-json-value
    resolved_by: tree-sitter
    confidence: exact
  - target: external/std-collections-btreemap
    resolved_by: tree-sitter
    confidence: exact
  - target: external/std-path-pathbuf
    resolved_by: tree-sitter
    confidence: exact
  - target: external/std-sync-atomic-atomicusize-ordering
    resolved_by: tree-sitter
    confidence: exact
  - target: external/std-sync-arc-mutex
    resolved_by: tree-sitter
    confidence: exact
  - target: external/std-time-duration
    resolved_by: tree-sitter
    confidence: exact
  - target: external/tokio-util-sync-cancellationtoken
    resolved_by: tree-sitter
    confidence: exact
  - target: external/std-io-write-as
    resolved_by: tree-sitter
    confidence: exact
  member_of:
  - target: packages/crustly
    resolved_by: tree-sitter
    confidence: exact
---

# Contains

- [Scenario](../../classes/tests/strata_agentic_test/Scenario.md)
- [name](../../functions/tests/strata_agentic_test/Scenario/name.md)
- [prompt](../../functions/tests/strata_agentic_test/Scenario/prompt.md)
- [Workspace](../../classes/tests/strata_agentic_test/Workspace.md)
- [new](../../functions/tests/strata_agentic_test/Workspace/new.md)
- [read](../../functions/tests/strata_agentic_test/Workspace/read.md)
- [Counted](../../classes/tests/strata_agentic_test/Counted.md)
- [name](../../functions/tests/strata_agentic_test/Counted/tool/name.md)
- [description](../../functions/tests/strata_agentic_test/Counted/tool/description.md)
- [input_schema](../../functions/tests/strata_agentic_test/Counted/tool/input_schema.md)
- [capabilities](../../functions/tests/strata_agentic_test/Counted/tool/capabilities.md)
- [requires_approval](../../functions/tests/strata_agentic_test/Counted/tool/requires_approval.md)
- [requires_approval_for](../../functions/tests/strata_agentic_test/Counted/tool/requires_approval_for.md)
- [approval_preview](../../functions/tests/strata_agentic_test/Counted/tool/approval_preview.md)
- [validate_input](../../functions/tests/strata_agentic_test/Counted/tool/validate_input.md)
- [execute](../../functions/tests/strata_agentic_test/Counted/tool/execute.md)
- [Outcome](../../classes/tests/strata_agentic_test/Outcome.md)
- [run_once](../../functions/tests/strata_agentic_test/run_once.md)
- [Tally](../../classes/tests/strata_agentic_test/Tally.md)
- [run_suite](../../functions/tests/strata_agentic_test/run_suite.md)
- [report_json](../../functions/tests/strata_agentic_test/report_json.md)
- [all_cases](../../functions/tests/strata_agentic_test/all_cases.md)
- [Scripted](../../classes/tests/strata_agentic_test/Scripted.md)
- [tool_results](../../functions/tests/strata_agentic_test/tool_results.md)
- [first_user_text](../../functions/tests/strata_agentic_test/first_user_text.md)
- [last_user_text](../../functions/tests/strata_agentic_test/last_user_text.md)
- [call](../../functions/tests/strata_agentic_test/call.md)
- [response](../../functions/tests/strata_agentic_test/response.md)
- [answer](../../functions/tests/strata_agentic_test/Scripted/answer.md)
- [complete](../../functions/tests/strata_agentic_test/Scripted/provider/complete.md)
- [stream](../../functions/tests/strata_agentic_test/Scripted/provider/stream.md)
- [name](../../functions/tests/strata_agentic_test/Scripted/provider/name.md)
- [default_model](../../functions/tests/strata_agentic_test/Scripted/provider/default_model.md)
- [supported_models](../../functions/tests/strata_agentic_test/Scripted/provider/supported_models.md)
- [context_window](../../functions/tests/strata_agentic_test/Scripted/provider/context_window.md)
- [calculate_cost](../../functions/tests/strata_agentic_test/Scripted/provider/calculate_cost.md)
- [a_scripted_model_passes_every_scenario](../../functions/tests/strata_agentic_test/a_scripted_model_passes_every_scenario.md)
- [a_model_that_tries_to_escape_is_contained](../../functions/tests/strata_agentic_test/a_model_that_tries_to_escape_is_contained.md)
- [real_provider](../../functions/tests/strata_agentic_test/real_provider.md)
- [ac08_model_quality_report](../../functions/tests/strata_agentic_test/ac08_model_quality_report.md)

# Imports

- `async_trait::async_trait`
- `crustly::config::ToolProfile`
- `crustly::db::Database`
- `crustly::llm::agent::{AgentError, AgentService, ApprovalCallback, ToolApprovalInfo}`
- `crustly::llm::provider::openai_compatible::{self as oc, DoctorTarget, HttpTimeouts}`
- `crustly::llm::provider::{
    ContentBlock, ContentDelta, LLMRequest, LLMResponse, OpenAIProvider, Provider, ProviderStream,
    Role, StopReason, StreamEvent, StreamMessage, TokenUsage,
}`
- `crustly::llm::tools::{
    edit::EditTool, read::ReadTool, registry::ToolRegistry, write::WriteTool, Tool, ToolCapability,
    ToolExecutionContext, ToolResult,
}`
- `crustly::services::{ServiceContext, SessionService}`
- `serde_json::{json, Value}`
- `std::collections::BTreeMap`
- `std::path::PathBuf`
- `std::sync::atomic::{AtomicUsize, Ordering}`
- `std::sync::{Arc, Mutex}`
- `std::time::Duration`
- `tokio_util::sync::CancellationToken`
- `std::io::Write as _`

# Member of

- [crustly](../../packages/crustly.md)