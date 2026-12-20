# Graph Report - crustly  (2026-12-20)

## Corpus Check
- 5140 files · ~1,321,262 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 7 file(s) not represented in the graph (top: (none) 2, .toml 2, .example 1)

## Summary
- 24623 nodes · 46672 edges · 827 communities (622 shown, 205 thin omitted)
- Extraction: 98% EXTRACTED · 2% INFERRED · 0% AMBIGUOUS · INFERRED: 859 edges (avg confidence: 0.77)
- Token cost: 458,485 input · 0 output

## Graph Freshness
- Built from commit: `d5babe2e`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- FileService
- OpenAIStreamState/new.md
- OpenAIProvider/new.md
- events.rs
- openai.rs
- ollama.rs
- factory.rs
- render.rs
- AgentContext
- repository/compaction.rs
- app.rs
- repository/message.md
- repository/plan.rs
- SecretString
- prompt_analyzer.rs
- Line
- plan_tool_security_tests.rs
- highlight.rs
- task.rs
- skill.rs
- DocParserTool
- todo_write.rs
- powershell.rs
- provider/openai_compatible.rs
- ProviderError
- logging.rs
- client.rs
- cli/mod.rs
- ErrorInfo
- apply_patch.rs
- error_scenarios_test.rs
- ollama_models.rs
- QwenProvider
- config/mod.rs
- Functions
- MockProvider
- agent/budget.md
- ContextStore
- StreamingMockProvider
- AnthropicProvider
- types.rs
- Value
- ToolResult
- db/mod.rs
- App
- register_project.md
- ToolResultCache
- MessageService
- .local
- retry_with_backoff
- bash.rs
- ssrf_guard.rs
- PlanService
- Classes
- transfer.rs
- 🚀 **Core Coding Features**
- JSON-to-Database Plan Storage Migration
- middleware.md
- send_message_with_tools_inner.md
- memory_semantic_test.md
- provider/openai_compatible.md
- instance.md
- Database
- SessionRepository
- notebook.rs
- ToolError
- 02-architecture.md
- dashscope_intl.md
- strata_agentic_test.rs
- ToolResult
- Testing Crustly with Ornith-1.0 9B (`ornith:9b`)
- 09-json-output.md
- 03-mixture-of-experts.md
- openai_compatible_test.md
- qwen.rs
- strata_agentic_test.md
- ServiceContext/pool.md
- Enhanced Tool System
- memory/embed.md
- edit.rs
- functions/index.md
- Clipboard Copy/Paste Integration (arboard)
- Local LLM & Catwalk Analysis
- subagents.md
- PlanDocument
- 🦙 Using Crustly with Ollama
- service.rs
- diagnose.md
- memory/model.md
- send_message_with_tools_inner.md
- memory/mod.rs
- gguf_metadata.rs
- Git Commit Summary
- 08-tool-calling.md
- Proposed Ollama Provider
- Startup Splash Screen
- Crustly Main Chat Interface
- logo.rs
- factory.md
- plan_crash_recovery_test.rs
- AgentService
- Modules
- next.md
- PromptAnalyzer
- CLI Framework (Clap v4)
- Changelog
- Database Layer (SQLite + SQLx)
- gemini.rs
- extract_think_tags
- Database Lock Recovery
- Completed Milestones
- Mock Providers (Streaming/Error/Working)
- 01-introduction.md
- AzureOpenAIProvider
- MCPClient.md
- LM Studio
- crustly.md
- check_plan_debug.sh
- Croissant Brand Image
- identify
- test_ctrl_keys.sh
- test_plan_mode.sh
- agent.rs
- runtime_metrics.md
- provider/sse.md
- gemma-4-26b-a4b/README.md
- plan_tests.rs
- 📝 Local Configuration with crustly.toml
- .local
- gemini.md
- 💡 Best Practices for Using Crustly
- registry.md
- 07-thinking-mode.md
- Architecture Documentation
- Currently Implemented (Sprint 11 Complete ✅)
- services/message.md
- ContextBudget
- decisions/README.md
- openai_compatible_test.rs
- Dependencies (by category, from Cargo.toml)
- middleware.rs
- round_pipeline.md
- id_for_root.md
- 20-benchmarks.md
- CI Workflow
- duration
- aliases.rs
- Supported Tasks
- openai.md
- powershell.md
- cmd_chat.md
- plan_tests.md
- 9. Capacités principales
- Session
- bash.md
- skill.md
- key.md
- types.md
- endpoint_is_local.md
- next.md
- src/plan.md
- Database/pool.md
- plan_tool_security_tests.md
- switch_mode.md
- tui/events.md
- uuid
- plan_mode_integration_test.rs
- error_scenarios_test.md
- tools/task.md
- capability.md
- client.md
- memory_consolidate_test.md
- tui/render.md
- edit.md
- cli.md
- todo_write.md
- MemoryRepository
- tui/error.md
- models.md
- memory/consolidate.md
- MemoryStore
- runner.md
- llama_cpp_download.rs
- cache.md
- render/render.md
- web_search.md
- glob.rs
- Architecture Validation
- apply_patch.md
- sandbox.md
- NNNN. Short title of the decision
- Module Coupling: cargo-modules vs graphify communities
- save_memory.md
- src/config.md
- db/retry.md
- web_fetch.md
- handle_event.md
- hardware_detect.rs
- azure.md
- handle_model_download_key.md
- create_new_session.md
- ServiceManager/context.md
- anthropic.md
- ollama.md
- try_handle_slash_command.md
- notebook.md
- llama_cpp_download.md
- Architecture Drift Check
- plan_mode_integration_test.md
- provider/trait.md
- tools/agent.md
- classes/index.md
- handle_plan_key.md
- strata_real_test.md
- highlight.md
- llama_cpp.rs
- router.md
- ToolExecutionContext/with_working_directory.md
- pdf_context.md
- MemoryStore/all.md
- render_help.md
- services/plan.md
- SessionService
- ollama_models.md
- tools/read.md
- services.md
- ollama_download.md
- plan_tool.md
- AGENTS.md
- CLAUDE.md
- Containers (C4 L2)
- credentials.rs
- logging.md
- semantic.md
- render_model_info.md
- file_read_cache.md
- glob.md
- tui/app.md
- http.md
- grep.md
- llama_cpp_models.rs
- tool_call_recovery.rs
- ask_user.md
- update-knowledge-graph.sh
- doc_parser.md
- architecture/context.md
- ls.md
- forget_memory.md
- open.md
- agent/context.md
- analyze-module-coupling.sh
- check-architecture-drift.sh
- generate-architecture-docs.sh
- generate-ctags.sh
- setup-graphify-hooks.sh
- validate-architecture.sh
- OllamaStreamState/on_chunk.md
- Contributing Guidelines
- AgentService
- Provider Trait
- Read-Only Mode
- Reasoning/Thinking Display Pipeline
- Tool Trait
- ToolRegistry
- TUI App
- Catwalk Provider Registry Service
- Catwalk Client Library
- Catwalk Integration (Spec)
- Context File Loading
- Profiling Support (pprof)
- Secret Management (zeroize)
- Shell Detection System
- Crustly Final Specification v3.0
- Modal Approval Dialog
- Auto-Approve Mode
- Approval System Implementation Notes
- Code Quality Report (Sprint 0)
- Windows MSVC dlltool Build Issue
- Approval System v2 Enhancements
- Local LLM Integration
- LSP Integration
- MCP Protocol Support
- Plugin System (WASM)
- Quick Wins (High Value, Low Effort)
- Claude Code Plan Mode (external reference)
- PlanDocument Structure
- PlanTask Structure
- Priority Matrix
- Project Rename: crusty to crustly
- Crabrace Integration (provider registry)
- Error Handling System (CrustlyError + ErrorCode)
- Sprint 0: Project Setup and Initialization
- Approval Timeout (auto-deny)
- Database Benchmark Suite (criterion)
- OpenAI Provider
- Sprint 10: Quick Wins + Multi-Provider Start
- Error Reporting Infrastructure (ErrorInfo)
- Rate Limit Detection & Handling
- Retry Logic with Exponential Backoff
- Sprint 11: Error Recovery & Resilience
- Repository Pattern
- Sprint 1: Database Layer
- Token & Cost Tracking
- Service Layer (Session/Message/File services)
- Sprint 3: Service Layer
- Agent Service
- Provider Abstraction Layer
- Sprint 4 Plan: LLM Integration
- Tool Framework (Tool trait + ToolRegistry)
- Sprint 5 Plan: Terminal User Interface
- Terminal User Interface (Ratatui)
- Sprint 5 Progress: TUI Phase 1
- Component Wiring (CLI to TUI)
- Sprint 6: Runnable Application
- Sprint 8: Enhanced Testing
- Sprint 8 Plan: Enhanced Testing
- Markdown Rendering (pulldown-cmark)
- Sprint 9: Enhanced TUI Experience
- Syntax Highlighting (syntect)
- Sprint 9 Plan: Enhanced TUI Experience
- Testing Summary
- MinGW-w64 Toolchain
- Windows dlltool.exe Build Issue
- Sprint 0 (Project Initialization)
- Catwalk (Superseded Provider Registry)
- Crabrace Provider Registry Server
- CrabraceConfig
- CrabraceIntegration
- LM Studio Local Provider (Crabrace Registry)
- Ollama Local Provider
- init_logging
- LogConfig
- Log Management CLI (crustly logs)
- Rust tracing Ecosystem
- LM Studio Local LLM Server
- OPENAI_BASE_URL Environment Variable
- OpenAI-Compatible API
- Cost and Token Tracking (Test Coverage)
- Crustly Manual Test Scenarios
- Session Management (Test Coverage)
- Crustly TUI
- Regex Keyword Detection
- Prompt Analyzer
- send_message (TUI App Integration)
- Hermes-Style Tool Calling
- Native Qwen-Agent Tool Format
- QwenProvider
- vLLM Inference Server
- Non-Interactive Run Command
- Implementation Summary
- PLAN.md Export
- Plan Mode
- Specification Review (Crustly vs Crush)
- sandbox.rs
- Circular Dependency Detection
- complete_response
- execute_next_plan_task
- execute_plan_tasks
- Plan Mode Read-Only Tool Restriction
- Topological Sort of Task Dependencies
- Model Info Panel (Ctrl+O)
- Provider Switch Dialog (Ctrl+W)
- Slash-Command Interception Layer
- tui-textarea Input Migration
- FSL-1.1-MIT License
- PR #14 — ollama-rs Integration
- PR #15 — TUI Ergonomics
- Ollama Embeddings Capability
- MemoryStore/recall.md
- Model Download Dialog (Ctrl+D)
- ollama-rs Crate
- OllamaProvider (Native)
- PerfMetrics
- Auto Mode
- Crush (Go Original)
- Local LLM Support
- Native Ollama Provider
- Ollama
- OS Keyring API Key Storage
- Phase 4 Tools (Claw Code Parity)
- /skills and /mcp Discovery Commands
- secret_scan.rs
- services/file.md
- repository/memory.md
- VectorIndex/contains.md
- render_approval.md
- with
- search_memory.md
- ollama_provider_from_config.md
- OpenAIProvider
- Config/load.md
- project_memory.md
- llama_cpp.md
- coalesce_input.md
- provider/retry.md
- PlanTaskStatus/parse.md
- AgentService/new.md
- keyring_report.md
- failed_task_stores_error_without_completion_timestamp.md
- pathbuf
- repo_with_projects.md
- qwen.md
- identify.md
- interfaces/index.md
- registry.rs
- code_exec.md
- vector_index.md
- create_provider.md
- Commands
- event_sender.md
- parse_markdown.md
- arc
- tool_call_from_content.md
- override_default_model.md
- parse_markdown
- try_create_gemini.md
- last_code_block.md
- switch_provider_to_ollama_model.md
- id_for_root.md
- config/openai_compatible.md
- configure_qwen.md
- spawn_context_discovery.md
- tui/render.md
- `llama-cpp-2` Integration Plan
- Spécification d'évaluation : chargement direct de modèles GGUF via `llama-cpp-2`
- Stratégie de différenciation : Crustly face à OpenCode
- ⚙️ Using Crustly with llama.cpp (in-process, no server)
- list_all_local_models.md
- check_path.md
- handle_memory_key.md
- TuiEvent
- aliases.md
- project_memory.rs
- build_memory_store.md
- logo.md
- parse_plain_text.md
- render_chat.md
- llama_cpp_grammar.rs
- src/app.md
- parallel_tool_dispatch.md
- put_embedding.md
- find.md
- recall.rs
- memory/code_knowledge.md
- semantic.rs
- pdf_context.rs
- Crustly Performance Improvement Plan
- utils/retry.md
- transfer.md
- http.rs
- App
- strata_real_test.rs
- App/provider_name.md
- paths.md
- flush_current_line.md
- render_message_lines.md
- render_model_download.md
- agent/compaction.rs
- anchors_are_replaced_listed_and_deleted_with_their_memory.md
- DocParserTool/tool/execute.md
- llama_cpp_model_lines.md
- ContentBlock
- memory/anchors.md
- GeminiProvider
- handle_end_tag.md
- render_plan.md
- provider/error.md
- memory_extraction_test.rs
- FailoverProvider
- plan_from_db.md
- 4. Architecture
- build.md
- memory_test.md
- Interfaces
- schema_check.md
- VectorIndex
- tools/context.md
- list_skills.md
- grep.rs
- llama_cpp_grammar.md
- from_layers.md
- LLMRequest
- crabrace.md
- save_memory.rs
- memory/recall.md
- PathBoundaryRule/permissionpolicy/evaluate.md
- OllamaProvider
- test_task_state_transitions.md
- CodeKnowledge
- classify_tier.md
- memory_code_knowledge_test.md
- exists.md
- plan_autorun_test.md
- v0.5.2 — Local-Model Reliability & Per-Model Tuning
- 🔒 Crustly's Security & Permission Model
- code_knowledge.rs
- MemoryCommands
- capability.rs
- ToolCacheConfig/default/default.md
- ROADMAP.md
- src/error.md
- to_policy.md
- MemoryStore/set_anchors.md
- ferris.md
- real_embedder_benchmark.md
- is_ok.md
- llama_cpp_models.md
- parse_anthropic_sse_stream.md
- context_with_file.md
- utils/retry.rs
- memory_code_knowledge_test.rs
- cmd_openai_compatible.md
- similarity.md
- OpenAIProvider/provider/stream.md
- OpenAIProvider/headers.md
- success.md
- memory/vector.md
- copy_last_response_to_clipboard.md
- with_context.md
- prompt_analyzer.md
- clear_input.md
- truncate_at_char_boundary.md
- compatible.md
- download_model.md
- semantic_scores.md
- read_value.md
- resolve_provider_api_keys.md
- secret_scan.md
- BashCommandAllowlist/permissionpolicy/evaluate.md
- memory_semantic_test.rs
- prefix.rs
- SkillTool
- memory/extract.md
- approval_dialog_details_view_shows_pretty_printed_json.md
- PlanDocument/new.md
- run_stream.md
- best_fitting_model.md
- repository/compaction.md
- is_vision_model.md
- MCPClient/connect.md
- AppMode
- extract_text_from_docx_xml.md
- list_ollama_models.md
- retry_with_backoff.md
- prompt_cache.md
- memory_review_fixes_test.md
- FailoverProvider/provider/complete.md
- .extract_thinking
- commits_to_an_offered_tool_call.md
- tui/app/App/new.md
- services/mod.rs
- OllamaProviderConfig/default/default.md
- runtime_metrics.rs
- sse.rs
- runner.rs
- forget_memory.rs
- PlanTaskStatus/parse.md
- DenyPathPrefixRule/permissionpolicy/evaluate.md
- arc
- reject.md
- MessageRepository
- LlamaCppProvider/new.md
- identifiers.md
- parse_system_profiler_json.md
- memory/recall.md
- supported_languages.md
- LlamaCppProvider/new.md
- search_memory.rs
- consolidate.rs
- deadline.rs
- benchmark-vs-opencode.sh
- from_openai_response.md
- cmd_init.md
- gguf_metadata.md
- Benchmarks
- resolve_skill_content.md
- extract_html_title.md
- merged_system_prompt.md
- hardware_fit.md
- v0.5.3 — In-Process llama.cpp, GGUF Management & a Local-Model Harness
- try_create_openai.md
- memory_line.md
- deadline.md
- resolve_download_source.md
- DatabaseConfig/default/default.md
- identify
- Crustly Persistent Memory v2: Technical Specification
- estimate_memory_bytes.md
- SamplingDefaults/default/default.md
- LLMRequest/new.md
- Role
- try_recall.md
- LoggingConfig/default/default.md
- copilot-instructions.md
- render_block.md
- select.md
- scan.md
- render_llama_cpp_models.md
- ModelRouter/default/default.md
- agent/prefix.md
- AnthropicProvider/provider/complete.md
- drain_valid_utf8.md
- memory_minor_fixes_test.md
- memory_repository_test.rs
- GGUF Model Management Improvement Plan (informed by `llamastash`)
- Strata Runtime Integration — Technical Specification v1.6
- LsTool/tool/execute.md
- list_local_models.md
- HttpTimeouts
- take.md
- ErrorCategory
- render_processing_indicator.md
- ferris.rs
- parse_nvidia_smi_csv.md
- parse_hf_shorthand.md
- quantization_hint_from_filename.md
- run_and_capture_stdout.md
- AgentConfig/default/default.md
- transcript.md
- semantic.md
- memory_store_test.rs
- parse_skill_frontmatter_value.md
- extract_metadata_from_core_xml.md
- WebFetchTool/tool/execute.md
- assistant_message.md
- check_url_not_blocked.md
- memory_vectors_test.rs
- .on_chunk
- memory_recall.md
- AnthropicProvider/new.md
- web_fetch.rs
- 📈 Status
- ErrorCode
- configure_agent.md
- llama_cpp_model_lines
- memory_test.rs
- Strata and other named OpenAI-compatible endpoints
- PlanService/create.md
- read_gguf_metadata.md
- parse_rocm_smi_json.md
- detect_nvidia.md
- parse_vulkaninfo_summary.md
- parse_split_gguf_filename.md
- HardwareInfo/budget_bytes.md
- DenyToolRule/new.md
- DisplayMessage
- TaskTool/tool/execute.md
- Cap/label.md
- trim_dxgi_description.md
- merge.md
- MCPClient
- ErrorInfo/error.md
- 2. Missing information
- doc_parser/test_tool_schema.md
- test_plan_state_transitions.md
- clip_has_audio_encoder_true_sets_is_audio_projector.md
- row_to_memory.md
- check_and_load_plan.md
- parameter_count_sums_across_tensor_dimensions.md
- hardware_detect.md
- gpu_vendor_from_pci_id.md
- vram_available_bytes.md
- PathBoundaryRule/check.md
- namespaced_tool_name.md
- provider/error.rs
- location.md
- stop_reason_for
- steps
- deduplicate_and_merge.md
- check_capabilities.md
- line.md
- find_syntax.md
- 15. Testing Strategy
- Top 5 improvements
- 23. Code knowledge from okf-rs (Phase 6, optional)
- 24. Implementation tasks
- with
- build_sampler.md
- GpuVendor
- tools/mod.rs
- map_ollama_error.md
- parse_size_string.md
- list_models.md
- available_space_at.md
- pull_model.md
- Deserialize
- nested_array_kv.md
- OpenAIProvider/provider/supported_models.md
- McpTool/new.md
- CodeKnowledge/resolve.md
- Review
- 11. Security and Privacy
- release.yml
- MemoryLifecycleConfig/default/default.md
- SubAgentsConfig/default/default.md
- PlanTaskRepository/get_incomplete_tasks.md
- test_anthropic_provider_creation.md
- strip_html_tags.md
- a_string_array_between_two_kv_pairs_is_skipped_correctly.md
- parses_architecture_name_context_length_and_chat_template.md
- with_lock.md
- PlanExecMode
- McpToolDef
- prune_keeps_only_the_current_model_and_counts_match.md
- detect_from_props.md
- rebind.md
- Capabilities/summary.md
- from_props.md
- detect_hardware.md
- ErrorInfo/new.md
- ErrorInfo/description.md
- 3. Configuration
- 6. Streaming Architecture
- 7. Tool Calling
- PromptAnalyzer/new.md
- PlanRepository/delete.md
- redact_and_omit.md
- run_with_timeout.md
- ModelRecorder/provider/complete.md
- Spec
- 1. Executive Summary
- 12. Automatic extraction (Phase 3)
- 9. Recall
- build-release
- include
- PullProgress/fraction.md
- all_tiers_resolve_to_non_empty_model.md
- CrustlyError
- try_create_azure.md
- complexity_stars.md
- resolve_skill_path.md
- resolve_skill.md
- send_request.md
- extract/check.md
- summary.md
- warning.md
- prompt_cache.rs
- 17. Development Lifecycle and Implementation Plan
- 4. Strata API Integration
- 11. Embeddings (Phase 2)
- 13. Lifecycle and path-scoped memories (Phase 4)
- 18. Testing
- tool_instructions_block.md
- with_strict.md
- skill_lookup_roots.md
- anthropic/test_supported_models.md
- acquire.md
- test_unsupported_format.md
- TaskStore/load.md
- should_extract.md
- cleanup_old_logs.md
- keyword_score.md
- passes_floor.md
- recency.md
- score.md
- test_error_info_with_retry.md
- color.md
- hints_skip_tools_that_are_not_available.md
- call_tool.md
- 12. Observability
- 5. Request Construction and Context
- 8. Error Handling
- 9. Cancellation and Lifecycle
- 14. Security and privacy
- create-release
- anthropic/test_context_window.md
- default_complexity.md
- 2. Baseline: Existing Systems
- Appendix C — References
- 10. Model-facing tools
- 6. Data model
- publish-crate
- 15. CLI and TUI
- allow_all_never_confers_trust.md
- test_task_failure.md
- ToolCallParser
- .bundle_time
- Status
- lib.rs
- test_max_chars_truncation.md
- test_parse_markdown_file.md
- list_skills_deduplicates_same_name_across_roots.md
- list_skills_discovers_legacy_flat_md_files.md
- list_skills_discovers_project_local_skills_with_frontmatter.md
- SkillTool/tool/validate_input.md
- test_validate_allows_namespaced_skill.md
- test_validate_valid_skill_name.md
- detects_authorization_and_cookie_headers.md
- only_the_rule_name_is_returned.md
- crustly
- help_screen_lists_commands_from_every_section.md
- plan_mode_shows_empty_state_without_a_plan.md
- fts_hits.md
- long_term_memory_tables_exist.md
- openai_compatible_test/read_request.md
- .category

## God Nodes (most connected - your core abstractions)
1. `Functions` - 2265 edges
2. `Classes` - 323 edges
3. `App` - 143 edges
4. `LLMRequest` - 128 edges
5. `Modules` - 126 edges
6. `MemoryStore` - 114 edges
7. `test_app()` - 104 edges
8. `ToolExecutionContext` - 96 edges
9. `AgentService` - 93 edges
10. `Provider` - 92 edges

## Surprising Connections (you probably didn't know these)
- `pipeline_consults_everyone_and_the_first_decision_wins()` --references--> `Fixed`  [INFERRED]
  src/llm/agent/middleware.rs → CHANGELOG.md
- `identify_gives_the_same_project_for_the_same_directory()` --calls--> `identify()`  [INFERRED]
  tests/memory_acceptance_test.rs → src/memory/project.rs
- `a_submodule_is_its_own_project_not_its_superprojects()` --calls--> `identify()`  [INFERRED]
  tests/memory_minor_fixes_test.rs → src/memory/project.rs
- `Strata` --references--> `Url`  [INFERRED]
  tests/strata_real_test.rs → src/llm/provider/types.rs
- `create_plan()` --references--> `SqlitePool`  [INFERRED]
  tests/plan_crash_recovery_test.rs → src/db/mod.rs

## Import Cycles
- 1-file cycle: `src/config/mod.rs -> src/config/mod.rs`
- 2-file cycle: `src/llm/tools/error.rs -> src/llm/tools/mod.rs -> src/llm/tools/error.rs`
- 2-file cycle: `src/db/repository/file.rs -> src/db/repository/mod.rs -> src/db/repository/file.rs`
- 2-file cycle: `src/services/file.rs -> src/services/mod.rs -> src/services/file.rs`
- 2-file cycle: `src/services/mod.rs -> src/services/session.rs -> src/services/mod.rs`
- 2-file cycle: `src/services/mod.rs -> src/services/plan.rs -> src/services/mod.rs`
- 2-file cycle: `src/config/mod.rs -> src/config/secrets.rs -> src/config/mod.rs`
- 2-file cycle: `src/config/mod.rs -> src/config/openai_compatible.rs -> src/config/mod.rs`
- 2-file cycle: `src/llm/agent/mod.rs -> src/llm/agent/service.rs -> src/llm/agent/mod.rs`
- 2-file cycle: `src/llm/agent/budget.rs -> src/llm/agent/mod.rs -> src/llm/agent/budget.rs`
- 2-file cycle: `src/tui/events.rs -> src/tui/mod.rs -> src/tui/events.rs`
- 2-file cycle: `src/tui/app.rs -> src/tui/mod.rs -> src/tui/app.rs`
- 2-file cycle: `src/db/repository/mod.rs -> src/db/repository/plan.rs -> src/db/repository/mod.rs`
- 2-file cycle: `src/db/repository/mod.rs -> src/db/repository/session.rs -> src/db/repository/mod.rs`
- 2-file cycle: `src/llm/tools/mod.rs -> src/llm/tools/trait.rs -> src/llm/tools/mod.rs`
- 2-file cycle: `src/llm/tools/mod.rs -> src/llm/tools/registry.rs -> src/llm/tools/mod.rs`
- 2-file cycle: `src/config/credentials.rs -> src/config/mod.rs -> src/config/credentials.rs`
- 2-file cycle: `src/tui/mod.rs -> src/tui/prompt_analyzer.rs -> src/tui/mod.rs`
- 2-file cycle: `src/db/repository/message.rs -> src/db/repository/mod.rs -> src/db/repository/message.rs`
- 2-file cycle: `src/memory/mod.rs -> src/memory/model.rs -> src/memory/mod.rs`

## Hyperedges (group relationships)
- **Crustly TUI Screenshot Gallery** — docs_screenshots_main_screen_chat_interface, docs_screenshots_deeply_analyse_deep_code_analysis, docs_screenshots_thinking_mode_thinking_indicator, docs_screenshots_help_screnn_help_screen, docs_screenshots_screenshot_2025_11_23_002028_lm_studio_session [INFERRED 0.90]

## Communities (827 total, 205 thin omitted)

### Community 0 - "FileService"
Cohesion: 0.22
Nodes (14): File, create_test_service(), FileService, test_count_files_in_session(), test_delete_file(), test_delete_files_for_session(), test_find_file_by_path(), test_get_file() (+6 more)

### Community 1 - "OpenAIStreamState/new.md"
Cohesion: 0.05
Nodes (43): Calls, Signature, Calls, Signature, Calls, Signature, Calls, Signature (+35 more)

### Community 2 - "OpenAIProvider/new.md"
Cohesion: 0.08
Nodes (18): Called by, Calls, Signature, Called by, Calls, Signature, Called by, Signature (+10 more)

### Community 3 - "events.rs"
Cohesion: 0.08
Nodes (45): a_crlf_pair_is_one_line_break(), a_single_key_stays_a_key(), bracketed_pastes_and_resizes_keep_their_order(), coalesce_input(), flush_run(), is_approve(), is_cancel(), is_clear_session() (+37 more)

### Community 4 - "openai.rs"
Cohesion: 0.07
Nodes (64): a_native_call_is_never_doubled_by_recovery(), a_printed_call_is_recovered_from_a_complete_reply(), a_printed_call_is_recovered_from_the_stream(), a_reply_without_timings_has_no_perf_metrics(), a_streamed_call_without_an_id_is_kept(), check_event_stream(), DEFAULT_CONNECT_TIMEOUT, DEFAULT_OPENAI_API_URL (+56 more)

### Community 5 - "ollama.rs"
Cohesion: 0.07
Nodes (37): bash_tool(), DEFAULT_NUM_CTX, DEFAULT_OLLAMA_HOST, fenced_call_in_prose_becomes_a_tool_use_block(), from_ollama_response_extracts_tool_calls(), from_ollama_response_falls_back_to_think_tags(), from_ollama_response_plain_text_with_final_data(), from_ollama_response_uses_explicit_thinking_field() (+29 more)

### Community 6 - "factory.rs"
Cohesion: 0.04
Nodes (51): Config, ProviderConfig, ProviderConfigs, QwenProviderConfig, test_local_config_path(), test_system_config_path(), a_cloud_key_is_not_sent_in_clear_text_to_another_machine(), absent_llama_cpp_config_does_not_affect_resolution() (+43 more)

### Community 7 - "render.rs"
Cohesion: 0.08
Nodes (52): a_new_session_costs_zero_not_minus_zero(), an_empty_chat_shows_ferris_and_a_welcome(), approval_dialog_details_view_shows_pretty_printed_json(), approval_dialog_shows_tool_name_capabilities_and_summarized_params(), assistant_message(), chat_follows_the_end_of_a_reply_whose_paragraphs_wrap(), chat_input_renders_textarea_contents_and_hint(), chat_message_perf_footer_reports_cold_and_warm_starts() (+44 more)

### Community 8 - "AgentContext"
Cohesion: 0.13
Nodes (14): AgentContext, test_add_message(), test_context_creation(), test_system_prompt(), test_token_estimation(), test_trim_to_fit(), test_usage_percentage(), test_would_exceed_limit() (+6 more)

### Community 10 - "app.rs"
Cohesion: 0.05
Nodes (106): a_multi_line_paste_is_inserted_whole_without_sending(), a_paste_in_a_view_without_text_input_does_nothing(), a_paste_in_the_download_dialog_fills_its_input_with_one_line(), altgr_at_sign_is_typed_not_treated_as_the_file_picker_shortcut(), altgr_backslash_reaches_the_input(), auto_mode_defaults_to_interactive(), chat_alt_enter_inserts_newline_as_non_kitty_fallback(), chat_backspace_deletes_at_cursor_not_always_the_last_char() (+98 more)

### Community 11 - "repository/message.md"
Cohesion: 0.03
Nodes (53): Signature, Calls, Signature, Calls, Signature, Calls, Signature, Calls (+45 more)

### Community 12 - "repository/plan.rs"
Cohesion: 0.13
Nodes (22): create_test_plan(), PlanRepository, PlanTaskRepository, row_to_plan_task(), setup_test_db(), TaskExecState, TaskExecStateRow, test_multiple_sessions_multiple_plans() (+14 more)

### Community 13 - "SecretString"
Cohesion: 0.06
Nodes (17): CrabraceConfig, default_auto_update(), default_base_url(), default_enabled(), default_update_interval(), test_default_config(), KEYRING_SERVICE, ProviderSecrets (+9 more)

### Community 14 - "prompt_analyzer.rs"
Cohesion: 0.12
Nodes (19): BASH_KEYWORDS, EDIT_FILE_KEYWORDS, FAST_KEYWORDS, hints_skip_tools_that_are_not_available(), PLAN_KEYWORDS, POWERFUL_KEYWORDS, PromptAnalyzer, READ_FILE_KEYWORDS (+11 more)

### Community 15 - "Line"
Cohesion: 0.14
Nodes (23): ToolApprovalRequest, approval_dialog_area(), feature_row(), help_about(), help_chat_mode(), help_features(), help_footer(), help_global_commands() (+15 more)

### Community 16 - "plan_tool_security_tests.rs"
Cohesion: 0.05
Nodes (40): acceptance_criteria_are_surfaced_at_start_and_completion(), completing_without_criteria_warns(), MAX_CONTEXT_LENGTH, MAX_DESCRIPTION_LENGTH, MAX_PLAN_FILE_SIZE, MAX_TITLE_LENGTH, PlanOperation, AddTask (+32 more)

### Community 17 - "highlight.rs"
Cohesion: 0.12
Nodes (17): find_syntax(), get_theme(), highlight_code(), is_language_supported(), supported_languages(), SYNTAX_SET, syntect_style_to_ratatui(), syntect_to_ratatui_color() (+9 more)

### Community 18 - "task.rs"
Cohesion: 0.07
Nodes (27): FileLock, get_store_path(), parse_priority(), parse_status(), short_id(), Task, TaskInput, TaskOperation (+19 more)

### Community 19 - "skill.rs"
Cohesion: 0.12
Nodes (30): frontmatter_name_matches(), list_skills(), list_skills_deduplicates_same_name_across_roots(), list_skills_discovers_legacy_flat_md_files(), list_skills_discovers_project_local_skills_with_frontmatter(), list_skills_does_not_panic_on_a_directory_with_no_skills_dir(), list_skills_falls_back_to_directory_name_without_frontmatter_name(), list_skills_includes_builtin_review_skill() (+22 more)

### Community 20 - "DocParserTool"
Cohesion: 0.08
Nodes (24): Captured, context_with_file(), DocParserInput, DocParserTool, DocumentMetadata, MAX_FILE_SIZE, ParsedMetadata, test_extract_html_title() (+16 more)

### Community 21 - "todo_write.rs"
Cohesion: 0.07
Nodes (26): default_priority(), ReadInput, render_todos(), test_render_todos_completed(), test_render_todos_empty(), test_validate_read_action(), test_validate_write_requires_todos(), test_validate_write_with_todos() (+18 more)

### Community 22 - "powershell.rs"
Cohesion: 0.09
Nodes (21): DANGEROUS_PATTERNS, execute_allows_read_only_command_in_plan_mode(), execute_blocks_dangerous_command_in_read_only_mode(), is_read_only_powershell(), make_ctx(), PowerShellInput, PowerShellTool, PS_EXECUTABLE (+13 more)

### Community 23 - "provider/openai_compatible.rs"
Cohesion: 0.05
Nodes (79): is_valid_instance_name(), as_positive_u32(), AuthState, Accepted, Failed, NotConfigured, NotRequired, Unknown (+71 more)

### Community 24 - "ProviderError"
Cohesion: 0.07
Nodes (27): AgentError, Cancelled, ContextTooLarge, Database, Internal, InvalidRequest, MaxIterationsExceeded, Provider (+19 more)

### Community 25 - "logging.rs"
Cohesion: 0.14
Nodes (10): init_debug_logging(), init_logging(), init_minimal_logging(), LogConfig, LoggerGuard, setup_from_cli(), test_log_config_builder(), test_log_config_default() (+2 more)

### Community 26 - "client.rs"
Cohesion: 0.10
Nodes (19): JsonRpcRequest, JsonRpcResponse, match_response_line(), matches_a_response_with_the_expected_id(), mcp_tool_always_requires_approval_regardless_of_empty_capabilities(), McpTool, missing_result_defaults_to_null(), namespaced_tool_name() (+11 more)

### Community 27 - "cli/mod.rs"
Cohesion: 0.03
Nodes (90): a_cloud_fallback_of_a_local_provider_is_announced(), auto_mode_bypasses_approval(), auto_mode_bypasses_approval_autoplan_gates_high_risk_tools_only(), auto_mode_bypasses_approval_fullauto_bypasses_everything(), auto_mode_bypasses_approval_interactive_never_bypasses(), autoplan_prompts_for_the_registered_code_and_shell_tool_names(), autoplan_prompts_for_unlisted_tools_with_risky_capabilities(), build_approval_callback() (+82 more)

### Community 28 - "ErrorInfo"
Cohesion: 0.09
Nodes (16): ErrorCategory, Config, Database, Input, Internal, Network, Tool, ErrorInfo (+8 more)

### Community 29 - "apply_patch.rs"
Cohesion: 0.07
Nodes (43): ADD_PREFIX, apply_hunks(), apply_hunks_errors_when_context_not_found(), apply_hunks_replaces_matched_context(), apply_hunks_second_hunk_searches_after_first(), ApplyPatchInput, ApplyPatchTool, BEGIN (+35 more)

### Community 30 - "error_scenarios_test.rs"
Cohesion: 0.09
Nodes (21): Signature, Signature, Signature, create_error_agent(), create_test_db(), ErrorMockProvider, ErrorType, ApiError (+13 more)

### Community 31 - "ollama_models.rs"
Cohesion: 0.13
Nodes (17): cmd_ollama(), client_for(), delete_model(), delete_model_succeeds_on_2xx(), generate_embeddings(), generate_embeddings_parses_response(), invalid_host_returns_error(), list_models() (+9 more)

### Community 32 - "QwenProvider"
Cohesion: 0.08
Nodes (12): QwenProvider, SamplingOverrides, test_calculate_cost_cloud(), test_calculate_cost_local(), test_calculate_cost_unknown_cloud_model_returns_zero(), test_context_window(), test_custom_default_model(), test_qwen_provider_creation() (+4 more)

### Community 33 - "config/mod.rs"
Cohesion: 0.03
Nodes (81): a_disabled_section_stays_disabled(), a_keyring_key_enables_a_provider_without_a_section(), AgentConfig, allow_bash_trusts_only_the_listed_read_only_programs(), api_key(), config_file(), DatabaseConfig, DebugConfig (+73 more)

### Community 34 - "Functions"
Cohesion: 0.00
Nodes (2265): absolute_path_outside_root_denied, absolute_path_to_nonexistent_file_in_subdir_allowed, absolute_path_to_nonexistent_file_inside_root_allowed, absolute_path_to_nonexistent_file_outside_root_still_denied, absolute_path_to_nonexistent_file_through_a_symlinked_root_allowed, acceptance_criteria_are_surfaced_at_start_and_completion, acquire, add_artifact (+2257 more)

### Community 35 - "MockProvider"
Cohesion: 0.17
Nodes (12): create_test_agent(), create_test_db(), MockProvider, test_config_loading(), test_database_persistence(), test_end_to_end_cost_tracking(), test_end_to_end_error_handling(), test_end_to_end_multi_turn_conversation() (+4 more)

### Community 36 - "agent/budget.md"
Cohesion: 0.02
Nodes (135): Signature, Signature, Signature, Signature, Signature, Called by, Calls, Signature (+127 more)

### Community 37 - "ContextStore"
Cohesion: 0.11
Nodes (14): ContextEntry, ContextInput, ContextOperation, AddDecision, AddFact, Clear, Delete, Get (+6 more)

### Community 38 - "StreamingMockProvider"
Cohesion: 0.11
Nodes (13): Signature, Signature, TokenUsage, StreamingMockProvider, test_provider_supports_streaming(), test_streaming_basic(), test_streaming_content_accumulation(), test_streaming_empty_response() (+5 more)

### Community 39 - "AnthropicProvider"
Cohesion: 0.07
Nodes (22): ANTHROPIC_API_URL, ANTHROPIC_VERSION, AnthropicError, AnthropicErrorDetail, AnthropicProvider, AnthropicRequest, AnthropicResponse, AnthropicTokenUsage (+14 more)

### Community 40 - "types.rs"
Cohesion: 0.08
Nodes (19): extract_think_tags(), extract_think_tags_multiple_blocks(), extract_think_tags_no_tags(), extract_think_tags_only_block(), extract_think_tags_single_block(), extract_think_tags_unclosed(), Message, MessageDelta (+11 more)

### Community 41 - "Value"
Cohesion: 0.05
Nodes (13): BigOutputTool, CountingTool, MockTool, NamedTool, StrictTool, WritingTool, ToolCapability, ExecuteShell (+5 more)

### Community 42 - "ToolResult"
Cohesion: 0.08
Nodes (24): AgentProfileConfig, AgentProfile, builtin_profiles(), configuration_overrides_fields_and_adds_profiles(), DEFAULT_PROFILE, names(), resolve_profiles(), the_built_in_profiles_exist_and_explorers_cannot_write() (+16 more)

### Community 43 - "db/mod.rs"
Cohesion: 0.10
Nodes (21): bundled_sqlite_supports_fts5_secure_delete(), deleting_a_session_cascades_to_its_messages(), foreign_keys_are_enforced(), migrating_from_pre_modernization_schema_preserves_existing_messages(), other_line_endings(), reconcile_line_endings(), test_connect_in_memory(), tilde_in_the_database_path_is_expanded_to_home() (+13 more)

### Community 44 - "App"
Cohesion: 0.05
Nodes (9): LlamaCppProviderConfig, McpServerStatus, App, app_with_extraction(), first_line(), plain_textarea(), plural(), starting_a_new_session_ends_the_previous_one() (+1 more)

### Community 45 - "register_project.md"
Cohesion: 0.02
Nodes (103): Signature, Signature, Called by, Signature, Called by, Signature, Called by, Signature (+95 more)

### Community 46 - "ToolResultCache"
Cohesion: 0.19
Nodes (11): ToolCacheConfig, cache_expires_after_ttl(), cache_hit_returns_same_result(), CacheEntry, CacheKey, invalidate_matching_drops_selected_tools_and_keeps_others(), ToolResultCache, ToolTtlConfig (+3 more)

### Community 47 - "MessageService"
Cohesion: 0.20
Nodes (15): create_test_service(), create_then_update_survives_a_file_backed_wal_pool(), MessageService, test_calculate_totals(), test_count_messages_in_session(), test_create_message(), test_delete_message(), test_delete_messages_for_session() (+7 more)

### Community 48 - ".local"
Cohesion: 0.10
Nodes (24): QwenFunction, QwenTool, test_clean_incomplete_markers(), test_fallback_does_not_corrupt_unrelated_fenced_code_block(), test_fallback_ignores_unrelated_json(), test_fallback_parses_bare_json_tool_call(), test_fallback_parses_fenced_json_tool_call(), test_fallback_rejects_unregistered_tool_name() (+16 more)

### Community 50 - "retry_with_backoff"
Cohesion: 0.17
Nodes (13): extract_retry_after(), parse_retry_seconds(), retry_with_backoff(), RetryConfig, test_calculate_delay(), test_extract_retry_after(), test_parse_retry_seconds(), test_retry_config_defaults() (+5 more)

### Community 51 - "bash.rs"
Cohesion: 0.10
Nodes (23): bash_runs_posix_in_the_requested_working_directory(), BashInput, BashTool, is_read_only_command(), MAX_TIMEOUT_OVERRIDE_MS, read_only_mode_allows_simple_safe_commands(), read_only_mode_rejects_chained_destructive_commands(), read_only_mode_rejects_git_config() (+15 more)

### Community 52 - "ssrf_guard.rs"
Cohesion: 0.14
Nodes (16): allows_public_addresses(), blocks_carrier_grade_nat_range(), blocks_cloud_metadata_link_local(), blocks_ipv4_mapped_blocked_address(), blocks_ipv6_unique_local_and_link_local(), blocks_loopback(), blocks_rfc1918_private_ranges(), check_url_not_blocked() (+8 more)

### Community 53 - "PlanService"
Cohesion: 0.20
Nodes (14): create_test_plan(), PlanService, setup_test_service(), test_service_atomic_json_write(), test_service_create_and_find(), test_service_delete(), test_service_export_import_roundtrip(), test_service_export_to_json() (+6 more)

### Community 54 - "Classes"
Cohesion: 0.01
Nodes (323): AgentContext, AgentError, AgentInput, AgentManifest, AgentResponse, AgentService, AgentServiceLauncher, AgentStreamResponse (+315 more)

### Community 55 - "transfer.rs"
Cohesion: 0.11
Nodes (33): a_file_without_the_section_is_unchanged(), backup_stamp(), backup_stamps_sort_by_time(), export(), EXPORT_VERSION, ExportedMemory, ExportFile, ExportScope (+25 more)

### Community 56 - "🚀 **Core Coding Features**"
Cohesion: 0.08
Nodes (24): 1. **Built-in Tool Execution System**, 2. **Syntax Highlighting for 100+ Languages**, 3. **Markdown Code Blocks**, 4. **Multi-line Input with Real Cursor Editing**, 5. **Session-Based Context**, 6. **Terminal-Native Workflow**, 7. **Local LLM Support (Privacy)**, 8. **Streaming Responses** (+16 more)

### Community 57 - "JSON-to-Database Plan Storage Migration"
Cohesion: 0.40
Nodes (5): SQLx Database Library, JSON-to-Database Plan Storage Migration, PlanService, .crustly_plan.json State File, Plan Mode Sequential Task Execution

### Community 58 - "middleware.md"
Cohesion: 0.01
Nodes (111): Signature, Signature, Signature, Signature, Signature, Signature, Signature, Signature (+103 more)

### Community 59 - "send_message_with_tools_inner.md"
Cohesion: 0.03
Nodes (58): Signature, Calls, Signature, Called by, Signature, Called by, Calls, Signature (+50 more)

### Community 60 - "memory_semantic_test.md"
Cohesion: 0.04
Nodes (54): Called by, Calls, Signature, Called by, Calls, Signature, Calls, Signature (+46 more)

### Community 61 - "provider/openai_compatible.md"
Cohesion: 0.02
Nodes (67): Signature, Signature, Signature, Signature, Signature, Signature, Signature, Signature (+59 more)

### Community 62 - "instance.md"
Cohesion: 0.06
Nodes (40): Calls, Signature, Calls, Signature, Calls, Signature, Calls, Signature (+32 more)

### Community 63 - "Database"
Cohesion: 0.10
Nodes (34): Database, id_for_root(), ProjectIdentity, open(), anchors_are_replaced_listed_and_deleted_with_their_memory(), anchors_of_archived_memories_are_not_listed_for_the_project(), at(), save() (+26 more)

### Community 64 - "SessionRepository"
Cohesion: 0.09
Nodes (8): App, FileRepository, test_file_crud(), test_file_list_by_session(), Repository, SessionRepository, test_session_archive(), test_session_crud()

### Community 65 - "notebook.rs"
Cohesion: 0.13
Nodes (12): Cell, minimal_notebook_json(), Notebook, NotebookEditTool, NotebookInput, NotebookOperation, AddCell, ClearOutputs (+4 more)

### Community 66 - "ToolError"
Cohesion: 0.05
Nodes (38): Result, test_tool_error_display(), ToolError, ApprovalRequired, Execution, FileNotFound, Internal, InvalidInput (+30 more)

### Community 67 - "02-architecture.md"
Cohesion: 0.08
Nodes (24): 10. Le Router, 11. Experts spécialisés, 12. Paramètres actifs, 13. Impact sur Ollama, 14. KV Cache, 15. Impact du contexte sur la mémoire, 16. Architecture et RTX 3060, 17. Recommandation Crustly (+16 more)

### Community 68 - "dashscope_intl.md"
Cohesion: 0.04
Nodes (39): Called by, Calls, Signature, Calls, Signature, Called by, Calls, Signature (+31 more)

### Community 69 - "strata_agentic_test.rs"
Cohesion: 0.05
Nodes (32): ToolProfile, Auto, Core, Full, ToolsConfig, a_model_that_tries_to_escape_is_contained(), a_scripted_model_passes_every_scenario(), ac08_model_quality_report() (+24 more)

### Community 70 - "ToolResult"
Cohesion: 0.05
Nodes (18): AskUserInput, AskUserTool, test_auto_approve_returns_placeholder(), test_validate_empty_question(), test_validate_valid_question(), test_validate_with_context(), CodeExecInput, CodeExecTool (+10 more)

### Community 71 - "Testing Crustly with Ornith-1.0 9B (`ornith:9b`)"
Cohesion: 0.09
Nodes (23): 10. Sign-off checklist, 11. References, 1. The model under test, 2. Required hardware, 3.1 Software prerequisites, 3.2 Build matrix (regression gate — run before any manual step), 3.3 Crustly config, 3. Environment setup (+15 more)

### Community 72 - "09-json-output.md"
Cohesion: 0.07
Nodes (26): 10. Sortie JSON pour Tool Calling, 11. Validation côté application, 12. Gestion des erreurs JSON, 13. Prompt système recommandé, 14. Paramètres Gemma recommandés, 15. Actions agent recommandées, 16. Exemple workflow complet, 17. JSON Streaming (+18 more)

### Community 73 - "03-mixture-of-experts.md"
Cohesion: 0.07
Nodes (27): 10. MoE et raisonnement, 11. Différence Dense vs MoE, 12. Impact sur la VRAM, 13. Quantification MoE, 14. Impact sur Ollama, 15. Optimisation Crustly, 16. Problèmes possibles du MoE, 17. MoE et agents autonomes (+19 more)

### Community 74 - "openai_compatible_test.md"
Cohesion: 0.03
Nodes (78): Signature, Signature, Signature, Signature, Called by, Calls, Signature, Calls (+70 more)

### Community 75 - "qwen.rs"
Cohesion: 0.08
Nodes (38): DASHSCOPE_CN_URL, DASHSCOPE_INTL_URL, DEFAULT_CONNECT_TIMEOUT, DEFAULT_POOL_IDLE_TIMEOUT, DEFAULT_TIMEOUT, find_after(), find_after_ignores_a_match_before_start(), find_after_returns_an_absolute_offset_not_a_relative_one() (+30 more)

### Community 76 - "strata_agentic_test.md"
Cohesion: 0.02
Nodes (64): Signature, Signature, Signature, Signature, Signature, Signature, Called by, Signature (+56 more)

### Community 77 - "ServiceContext/pool.md"
Cohesion: 0.02
Nodes (96): Called by, Calls, Signature, Called by, Calls, Signature, Called by, Calls (+88 more)

### Community 79 - "memory/embed.md"
Cohesion: 0.03
Nodes (60): Signature, Signature, Signature, Signature, Signature, Signature, Signature, Signature (+52 more)

### Community 80 - "edit.rs"
Cohesion: 0.08
Nodes (31): a_replace_all_that_would_repeat_a_neighbour_is_refused(), a_replacement_that_repeats_the_following_lines_is_caught(), a_replacement_that_repeats_the_preceding_lines_is_caught(), an_edit_that_repeats_a_neighbour_keeps_it_once(), context(), EditInput, EditOperation, DeleteLines (+23 more)

### Community 81 - "functions/index.md"
Cohesion: 0.01
Nodes (173): Functions, Calls, Signature, Called by, Calls, Signature, Called by, Signature (+165 more)

### Community 85 - "subagents.md"
Cohesion: 0.03
Nodes (78): Calls, Signature, Calls, Signature, Called by, Calls, Signature, Calls (+70 more)

### Community 86 - "PlanDocument"
Cohesion: 0.04
Nodes (32): ExecutionSummary, InterruptedPlan, PlanDocument, PlanStatus, Approved, Cancelled, Completed, Draft (+24 more)

### Community 87 - "🦙 Using Crustly with Ollama"
Cohesion: 0.11
Nodes (19): "Connection refused" at `localhost:11434`, Increasing context window, "Model not found" error, Option A: Configuration File (Recommended), Option B: Environment Variables (Quick Start), Prerequisites, Quick Troubleshooting Checklist, Recommended Models for Crustly + Ollama (+11 more)

### Community 88 - "service.rs"
Cohesion: 0.11
Nodes (74): a_background_sub_agent_is_collected_with_its_report(), a_cancelled_reply_keeps_its_partial_text_as_incomplete(), a_cancelled_request_stops_with_cancelled(), a_claimed_edit_that_was_not_made_is_sent_back(), a_failing_provider_falls_back_and_says_so(), a_nearly_full_window_is_cut_deeper_before_sending(), a_refused_forget_deletes_nothing_and_the_prompt_shows_the_memory(), a_refused_global_save_stores_nothing() (+66 more)

### Community 89 - "diagnose.md"
Cohesion: 0.04
Nodes (51): Called by, Signature, Called by, Signature, Called by, Signature, Called by, Calls (+43 more)

### Community 90 - "memory/model.md"
Cohesion: 0.03
Nodes (52): Signature, Signature, Signature, Signature, Signature, Signature, Signature, Signature (+44 more)

### Community 91 - "send_message_with_tools_inner.md"
Cohesion: 0.04
Nodes (43): Called by, Calls, Signature, Calls, Signature, Calls, Signature, Called by (+35 more)

### Community 92 - "memory/mod.rs"
Cohesion: 0.03
Nodes (83): MemoryConfig, MemoryEmbeddingsConfig, actor_for(), DEFAULT_IMPORTANCE, embedder_from_config(), EmbedderParts, KEYWORD_LIMIT, RECENT_WORK_ENTRIES (+75 more)

### Community 93 - "gguf_metadata.rs"
Cohesion: 0.06
Nodes (70): a_string_array_between_two_kv_pairs_is_skipped_correctly(), arrays_nested_past_the_depth_cap_are_rejected_without_recursing(), bits_per_weight(), BoundedReader, BoundedReader<R>, clip_has_audio_encoder_true_sets_is_audio_projector(), clip_has_vision_encoder_false_does_not_set_is_vision_projector(), clip_has_vision_encoder_true_sets_is_vision_projector() (+62 more)

### Community 94 - "Git Commit Summary"
Cohesion: 0.04
Nodes (46): Attribution, Branch, By Category, By Sprint, Claude-Specific .gitignore Additions, Clean Working Directory ✅, Code Quality, Code Quality (+38 more)

### Community 95 - "08-tool-calling.md"
Cohesion: 0.07
Nodes (26): 10. Outils recommandés pour Crustly, 11. Exemple workflow développeur, 12. Gestion des erreurs, 13. Bonnes pratiques, 14. Paramètres recommandés Gemma 4, 15. Prompt système recommandé, 16. Sécurité Agent, 17. Résumé (+18 more)

### Community 98 - "Crustly Main Chat Interface"
Cohesion: 0.22
Nodes (9): Deep Code Analysis Session, Qwen 2.5 Coder Local Model, Help & Commands Screen, Session Management Feature, Crustly Main Chat Interface, Keyboard Shortcuts Bar (Ctrl+H/K/L/N/C), Status Bar (Session / Model / Tokens / Cost), Local LLM Session (qwen2.5-coder-14b) (+1 more)

### Community 99 - "logo.rs"
Cohesion: 0.33
Nodes (5): get_croissant(), get_logo(), get_logo_with_version(), get_small_logo(), test_logo_with_version()

### Community 100 - "factory.md"
Cohesion: 0.03
Nodes (36): Signature, Signature, Signature, Signature, Signature, Signature, Signature, Signature (+28 more)

### Community 101 - "plan_crash_recovery_test.rs"
Cohesion: 0.44
Nodes (8): crash_recovery_resumes_at_correct_task(), create_plan(), create_session(), failed_task_stores_error_without_completion_timestamp(), interrupted_plan_none_when_all_done(), interrupted_plan_resumes_at_lowest_incomplete(), minimal_task(), task_state_transitions_correct_order()

### Community 102 - "AgentService"
Cohesion: 0.05
Nodes (20): McpExpose, Always, FullProfile, Never, ContextUsage, AgentResponse, AgentService, AgentStreamResponse (+12 more)

### Community 103 - "Modules"
Cohesion: 0.02
Nodes (126): agent, agent, aliases, anthropic, app, app, apply_patch, ask_user (+118 more)

### Community 104 - "next.md"
Cohesion: 0.05
Nodes (37): Calls, Signature, Calls, Signature, Calls, Signature, Calls, Signature (+29 more)

### Community 107 - "Changelog"
Cohesion: 0.04
Nodes (46): Also, `apply_patch` Tool, AWS Bedrock Support, Bug Fixes & Dependency Upgrades, Changelog, Claude Code / Qwen Compatibility Layer, Codebase Index, Commands (+38 more)

### Community 109 - "gemini.rs"
Cohesion: 0.07
Nodes (54): build_gemini_error(), DEFAULT_CONNECT_TIMEOUT, DEFAULT_GEMINI_API_URL, DEFAULT_POOL_IDLE_TIMEOUT, DEFAULT_TIMEOUT, gemini_role(), GeminiCandidate, GeminiContent (+46 more)

### Community 112 - "Completed Milestones"
Cohesion: 0.09
Nodes (22): Backlog (Post-1.0), Completed Milestones, Crustly Roadmap, Guiding Principles, Upcoming Milestones, v0.1 — Foundation, v0.2 — Multi-Provider & Advanced Tools, v0.3 — Workflow & Intelligence (+14 more)

### Community 114 - "01-introduction.md"
Cohesion: 0.10
Nodes (19): 10. Fenêtre de contexte 256k, 11. Limites du contexte, 12. Gemma 4 et raisonnement, 13. Pourquoi Gemma 4 est intéressant en local, 14. Cas d'utilisation recommandés, 15. Conclusion, 1. Présentation, 2. Positionnement dans la famille Gemma (+11 more)

### Community 116 - "AzureOpenAIProvider"
Cohesion: 0.20
Nodes (5): AzureOpenAIProvider, test_azure_context_window(), test_azure_cost_calculation(), test_azure_provider_creation(), test_azure_supported_models()

### Community 119 - "crustly.md"
Cohesion: 0.04
Nodes (40): Signature, Signature, Signature, Knowledge Base, Modules, Contains, Imports, Member of (+32 more)

### Community 122 - "identify"
Cohesion: 0.12
Nodes (20): identify(), a_save_during_a_response_is_announced_in_the_chat(), approve_makes_a_pending_memory_active(), enter_shows_details_with_the_history(), episodes(), forget_asks_first_and_deletes_only_on_y(), forget_asks_first_and_deletes_only_with_yes(), last_note() (+12 more)

### Community 126 - "agent.rs"
Cohesion: 0.10
Nodes (16): a_failed_report_is_a_failed_tool_call(), action_of(), AgentInput, AgentTool, FakeLauncher, is_blank(), older_type_hints_map_to_profiles(), parse_id() (+8 more)

### Community 128 - "runtime_metrics.md"
Cohesion: 0.04
Nodes (46): Signature, Signature, Called by, Calls, Signature, Called by, Calls, Signature (+38 more)

### Community 132 - "provider/sse.md"
Cohesion: 0.05
Nodes (43): Signature, Signature, Called by, Calls, Signature, Calls, Signature, Calls (+35 more)

### Community 136 - "gemma-4-26b-a4b/README.md"
Cohesion: 0.12
Nodes (16): Basic API, Crustly Recommendations, Documentation Structure, Gemma 4 26B A4B MoE, Minimum, Model Summary, Next Chapter, Ollama Installation (+8 more)

### Community 137 - "plan_tests.rs"
Cohesion: 0.14
Nodes (22): create_test_plan(), create_test_task(), test_add_task(), test_complex_dependency_chain(), test_count_by_status(), test_get_task(), test_get_task_mut(), test_is_complete() (+14 more)

### Community 138 - "📝 Local Configuration with crustly.toml"
Cohesion: 0.13
Nodes (14): Configuration 1: LM Studio (Windows), Configuration 2: Ollama (Linux), Configuration 3: Cloud API (Anthropic), Configuration 4: Multiple Providers (Hybrid), Configuration File Locations, Configuration Tips, Creating Your Local Configuration File, Example Configurations for Different Setups (+6 more)

### Community 139 - ".local"
Cohesion: 0.17
Nodes (7): test_hermes_tools_format(), test_native_qwen_tools_format(), test_sampling_defaults_qwen25_coder_local(), test_sampling_defaults_qwen3_non_thinking(), test_sampling_defaults_unrecognized_model_name_is_conservative(), test_sampling_explicit_request_top_p_wins(), test_text_sent_with_tool_results_follows_them()

### Community 140 - "gemini.md"
Cohesion: 0.01
Nodes (126): Signature, Signature, Signature, Signature, Signature, Signature, Signature, Signature (+118 more)

### Community 141 - "💡 Best Practices for Using Crustly"
Cohesion: 0.14
Nodes (13): 1. **Codebase Exploration**, 2. **Deep Code Analysis**, 3. **Bug Investigation**, 4. **Feature Implementation**, 5. **Documentation Generation**, 6. **Dependency Analysis**, 💡 Best Practices for Using Crustly, ❌ Ineffective Prompts (To Avoid) (+5 more)

### Community 142 - "registry.md"
Cohesion: 0.02
Nodes (111): Calls, Signature, Called by, Calls, Calls, Signature, Signature, Called by (+103 more)

### Community 143 - "07-thinking-mode.md"
Cohesion: 0.15
Nodes (12): 1. Introduction, 2. Activer/désactiver le thinking, 3. Format de sortie, 4. Gestion en conversation multi-tours, 5. Ce qu'Ollama gère automatiquement, 6. Correspondance avec l'implémentation Crustly, 7. Bonnes pratiques, Chapitre suivant (+4 more)

### Community 144 - "Architecture Documentation"
Cohesion: 0.29
Nodes (6): Architecture Documentation, Phase 1 - crate facts and C4 diagrams, Phase 2 - validation (unused deps, import cycles, orphan modules), Phase 3 - module coupling vs graphify communities, Phase 4 - editor symbol index, ADRs, and doc-drift check, What this is not

### Community 145 - "Currently Implemented (Sprint 11 Complete ✅)"
Cohesion: 0.12
Nodes (15): CLI Commands, Configuration System, Cost & Token Tracking, Currently Implemented (Sprint 11 Complete ✅), Database & Persistence, Developer Experience, Error Recovery & Resilience (Sprint 11), ✨ Features (+7 more)

### Community 146 - "services/message.md"
Cohesion: 0.02
Nodes (122): Signature, Signature, Called by, Signature, Called by, Calls, Signature, Calls (+114 more)

### Community 147 - "ContextBudget"
Cohesion: 0.12
Nodes (16): budget(), calibration_from(), calibration_from_keeps_upward_corrections_only(), calibration_never_goes_below_one(), calibration_scales_the_estimate_up(), completion_budget_is_never_zero_and_never_above_the_cap(), ContextBudget, DEFAULT_CONTEXT_WINDOW (+8 more)

### Community 148 - "decisions/README.md"
Cohesion: 0.05
Nodes (32): 0001. Record architecture decisions, Consequences, Context, Decision, 0002. Use sqlx exclusively, not rusqlite, Consequences, Context, Decision (+24 more)

### Community 149 - "openai_compatible_test.rs"
Cohesion: 0.13
Nodes (57): ac01_legacy_v1_base_url_reaches_chat_completions_with_its_key(), ac04_bearer_header_only_with_a_key(), ac05_first_text_arrives_before_completion(), ac05_streaming_reply_is_decoded_incrementally(), ac06_keep_alives_reset_the_idle_timer_and_a_stall_times_out(), ac07_duplicate_ids_and_nameless_calls_are_refused(), ac07_invalid_arguments_stay_invalid_and_missing_ids_are_filled(), ac07_tool_calls_are_assembled_from_fragments() (+49 more)

### Community 150 - "Dependencies (by category, from Cargo.toml)"
Cohesion: 0.08
Nodes (23): Async Runtime, CLI Framework, Concurrent Data Structures, Configuration, Crate, Database, Dependencies (by category, from Cargo.toml), Document Parsing (+15 more)

### Community 151 - "middleware.rs"
Cohesion: 0.07
Nodes (41): Fixed, a_change_is_claimed_in_the_first_person_or_passively_about_a_file(), a_claim_after_a_real_change_is_accepted(), a_claimed_change_with_no_change_is_sent_back_once(), an_answer_that_claims_nothing_is_accepted(), answer(), call(), claims_a_change() (+33 more)

### Community 152 - "round_pipeline.md"
Cohesion: 0.10
Nodes (15): Called by, Signature, Called by, Calls, Signature, Called by, Calls, Signature (+7 more)

### Community 153 - "id_for_root.md"
Cohesion: 0.04
Nodes (38): Called by, Calls, Signature, Called by, Calls, Signature, Called by, Calls (+30 more)

### Community 154 - "20-benchmarks.md"
Cohesion: 0.20
Nodes (9): 1. Famille Gemma 4 comparée, 2. Benchmarks généraux, 3. Vision, 4. Audio, 5. Long Context, 6. Lecture des résultats pour Crustly, Benchmarks, Chapitre suivant (+1 more)

### Community 156 - "duration"
Cohesion: 0.13
Nodes (15): bench_message_insert(), bench_message_query(), bench_session_create(), bench_session_get(), bench_session_list(), setup_test_db(), bench_keyword_recall(), bench_vector_search() (+7 more)

### Community 158 - "Supported Tasks"
Cohesion: 0.33
Nodes (6): Data, DevOps, Documentation, Infrastructure, Programming, Supported Tasks

### Community 159 - "openai.md"
Cohesion: 0.03
Nodes (35): Signature, Signature, Signature, Signature, Signature, Signature, Signature, Signature (+27 more)

### Community 160 - "powershell.md"
Cohesion: 0.03
Nodes (45): Signature, Signature, Called by, Calls, Signature, Called by, Signature, Signature (+37 more)

### Community 161 - "cmd_chat.md"
Cohesion: 0.04
Nodes (35): Called by, Calls, Signature, Calls, Signature, Called by, Calls, Signature (+27 more)

### Community 162 - "plan_tests.md"
Cohesion: 0.04
Nodes (48): Called by, Calls, Signature, Calls, Signature, Calls, Signature, Calls (+40 more)

### Community 163 - "9. Capacités principales"
Cohesion: 0.40
Nodes (5): 9. Capacités principales, Compréhension de code, Debugging, Génération, Refactoring

### Community 164 - "Session"
Cohesion: 0.11
Nodes (18): Attachment, CompactionRecord, interrupted_plan_from_tasks(), Message, Plan, PlanTask, PlanTaskStatus, Done (+10 more)

### Community 165 - "bash.md"
Cohesion: 0.03
Nodes (67): Signature, Signature, Calls, Signature, Calls, Signature, Called by, Signature (+59 more)

### Community 166 - "skill.md"
Cohesion: 0.06
Nodes (17): Signature, Signature, Signature, Signature, Signature, Signature, Signature, Signature (+9 more)

### Community 167 - "key.md"
Cohesion: 0.02
Nodes (93): Calls, Signature, Calls, Signature, Called by, Signature, Called by, Signature (+85 more)

### Community 168 - "types.md"
Cohesion: 0.02
Nodes (69): Signature, Signature, Signature, Signature, Signature, Signature, Signature, Signature (+61 more)

### Community 169 - "endpoint_is_local.md"
Cohesion: 0.05
Nodes (31): Calls, Signature, Called by, Signature, Called by, Calls, Signature, Called by (+23 more)

### Community 170 - "next.md"
Cohesion: 0.05
Nodes (38): Called by, Signature, Called by, Signature, Signature, Signature, Signature, Signature (+30 more)

### Community 171 - "src/plan.md"
Cohesion: 0.03
Nodes (55): Signature, Signature, Signature, Signature, Signature, Signature, Signature, Signature (+47 more)

### Community 172 - "Database/pool.md"
Cohesion: 0.01
Nodes (147): Calls, Signature, Called by, Calls, Signature, Calls, Signature, Calls (+139 more)

### Community 173 - "plan_tool_security_tests.md"
Cohesion: 0.04
Nodes (41): Calls, Signature, Calls, Signature, Signature, Signature, Calls, Signature (+33 more)

### Community 174 - "switch_mode.md"
Cohesion: 0.03
Nodes (56): Called by, Calls, Signature, Called by, Calls, Signature, Called by, Calls (+48 more)

### Community 175 - "tui/events.md"
Cohesion: 0.02
Nodes (88): Signature, Signature, Signature, Signature, Signature, Called by, Signature, Called by (+80 more)

### Community 176 - "uuid"
Cohesion: 0.08
Nodes (21): AutoRunMode, AutoPlan, FullAutonomous, PauseReason, LoopDetected, RiskThresholdExceeded, TaskFailed, UserRequest (+13 more)

### Community 177 - "plan_mode_integration_test.rs"
Cohesion: 0.36
Nodes (11): create_multi_task_plan(), setup_test_env(), test_end_to_end_plan_creation_and_retrieval(), test_get_most_recent_plan_integration(), test_json_export_import_integration(), test_multiple_concurrent_plans_for_same_session(), test_multiple_sessions_with_separate_plans(), test_plan_deletion_with_cascade() (+3 more)

### Community 178 - "error_scenarios_test.md"
Cohesion: 0.03
Nodes (41): Signature, Signature, Signature, Called by, Signature, Called by, Calls, Signature (+33 more)

### Community 179 - "tools/task.md"
Cohesion: 0.05
Nodes (20): Signature, Signature, Signature, Signature, Signature, Signature, Signature, Signature (+12 more)

### Community 180 - "capability.md"
Cohesion: 0.12
Nodes (9): Signature, Signature, Signature, Signature, Signature, Signature, Contains, Imports (+1 more)

### Community 181 - "client.md"
Cohesion: 0.05
Nodes (27): Signature, Signature, Signature, Signature, Signature, Signature, Called by, Signature (+19 more)

### Community 182 - "memory_consolidate_test.md"
Cohesion: 0.03
Nodes (65): Signature, Signature, Called by, Signature, Called by, Signature, Called by, Signature (+57 more)

### Community 183 - "tui/render.md"
Cohesion: 0.02
Nodes (55): Calls, Signature, Calls, Signature, Calls, Signature, Calls, Signature (+47 more)

### Community 184 - "edit.md"
Cohesion: 0.03
Nodes (64): Signature, Signature, Signature, Signature, Calls, Signature, Calls, Signature (+56 more)

### Community 185 - "cli.md"
Cohesion: 0.02
Nodes (77): Signature, Signature, Signature, Signature, Signature, Signature, Signature, Signature (+69 more)

### Community 186 - "todo_write.md"
Cohesion: 0.03
Nodes (38): Signature, Signature, Signature, Signature, Signature, Signature, Signature, Signature (+30 more)

### Community 187 - "MemoryRepository"
Cohesion: 0.10
Nodes (8): InsertMemory, MEMORY_COLUMNS, MemoryRepository, record_event(), row_to_memory(), scope_columns(), timestamp(), ProjectId

### Community 188 - "tui/error.md"
Cohesion: 0.17
Nodes (7): Signature, Signature, Signature, Signature, Contains, Imports, Member of

### Community 189 - "models.md"
Cohesion: 0.04
Nodes (32): Signature, Signature, Signature, Signature, Signature, Signature, Signature, Signature (+24 more)

### Community 190 - "memory/consolidate.md"
Cohesion: 0.08
Nodes (19): Signature, Calls, Signature, Calls, Signature, Calls, Signature, Called by (+11 more)

### Community 191 - "MemoryStore"
Cohesion: 0.09
Nodes (16): MemoryStore, RecallRequest, globs_match_paths_and_stop_at_directories(), globs_that_leave_the_project_are_refused(), lexical(), matches(), MAX_GLOB_CHARS, MAX_GLOBS (+8 more)

### Community 192 - "runner.md"
Cohesion: 0.05
Nodes (29): Signature, Called by, Calls, Signature, Called by, Signature, Called by, Calls (+21 more)

### Community 193 - "llama_cpp_download.rs"
Cohesion: 0.10
Nodes (20): delete_model(), build_llama_cpp_provider(), build_provider_without_feature_reports_a_clear_error(), detect_hardware_summary(), filter_local(), filter_local_empty_query_returns_all(), filter_local_matches_display_name_even_when_filename_does_not(), filter_local_matches_substring_case_insensitive() (+12 more)

### Community 194 - "cache.md"
Cohesion: 0.05
Nodes (41): Called by, Calls, Signature, Called by, Calls, Signature, Calls, Signature (+33 more)

### Community 195 - "render/render.md"
Cohesion: 0.06
Nodes (21): Called by, Signature, Called by, Calls, Called by, Signature, Called by, Signature (+13 more)

### Community 196 - "web_search.md"
Cohesion: 0.07
Nodes (15): Signature, Signature, Signature, Signature, Signature, Signature, Signature, Signature (+7 more)

### Community 197 - "glob.rs"
Cohesion: 0.14
Nodes (9): context(), GlobInput, GlobTool, test_glob_matches_recursive_pattern(), test_glob_no_matches(), test_glob_respects_gitignore(), test_glob_respects_limit(), test_execution_context() (+1 more)

### Community 198 - "Architecture Validation"
Cohesion: 0.33
Nodes (5): Architecture Validation, Cycles (0 found), Import Cycles & Orphan Modules (docs/graph/graph.json), Orphan Modules (44 graph-only candidates), Unused Dependencies (cargo-machete)

### Community 199 - "apply_patch.md"
Cohesion: 0.03
Nodes (51): Signature, Signature, Signature, Signature, Signature, Signature, Called by, Calls (+43 more)

### Community 200 - "sandbox.md"
Cohesion: 0.04
Nodes (25): Signature, Signature, Signature, Signature, Signature, Signature, Signature, Signature (+17 more)

### Community 201 - "NNNN. Short title of the decision"
Cohesion: 0.40
Nodes (4): Consequences, Context, Decision, NNNN. Short title of the decision

### Community 202 - "Module Coupling: cargo-modules vs graphify communities"
Cohesion: 0.40
Nodes (4): Cross-directory module dependencies (rust-analyzer-verified), Directory cohesion (graphify community spread), Layering check against docs/architecture/containers.md, Module Coupling: cargo-modules vs graphify communities

### Community 203 - "save_memory.md"
Cohesion: 0.03
Nodes (53): Signature, Signature, Calls, Signature, Called by, Calls, Signature, Calls (+45 more)

### Community 204 - "src/config.md"
Cohesion: 0.01
Nodes (100): Signature, Signature, Signature, Signature, Signature, Signature, Signature, Signature (+92 more)

### Community 205 - "db/retry.md"
Cohesion: 0.05
Nodes (39): Signature, Called by, Signature, Called by, Signature, Called by, Signature, Called by (+31 more)

### Community 206 - "web_fetch.md"
Cohesion: 0.05
Nodes (25): Signature, Signature, Signature, Signature, Signature, Called by, Signature, Calls (+17 more)

### Community 207 - "handle_event.md"
Cohesion: 0.03
Nodes (49): Calls, Signature, Calls, Signature, Calls, Signature, Called by, Signature (+41 more)

### Community 208 - "hardware_detect.rs"
Cohesion: 0.07
Nodes (41): detect_amd_rocm(), detect_apple_display(), detect_hardware(), detect_hardware_is_cached_across_calls(), detect_hardware_uncached(), detect_nvidia(), detect_vulkan_fallback(), detect_windows_dxgi() (+33 more)

### Community 209 - "azure.md"
Cohesion: 0.05
Nodes (30): Signature, Called by, Calls, Signature, Called by, Signature, Calls, Signature (+22 more)

### Community 210 - "handle_model_download_key.md"
Cohesion: 0.06
Nodes (28): Called by, Calls, Signature, Called by, Calls, Signature, Calls, Signature (+20 more)

### Community 211 - "create_new_session.md"
Cohesion: 0.04
Nodes (38): Called by, Calls, Signature, Called by, Calls, Signature, Called by, Calls (+30 more)

### Community 212 - "ServiceManager/context.md"
Cohesion: 0.03
Nodes (51): Signature, Signature, Called by, Signature, Called by, Signature, Called by, Signature (+43 more)

### Community 213 - "anthropic.md"
Cohesion: 0.09
Nodes (12): Signature, Signature, Signature, Signature, Signature, Signature, Signature, Signature (+4 more)

### Community 214 - "ollama.md"
Cohesion: 0.02
Nodes (95): Signature, Signature, Signature, Signature, Called by, Signature, Calls, Signature (+87 more)

### Community 215 - "try_handle_slash_command.md"
Cohesion: 0.05
Nodes (29): Called by, Calls, Signature, Called by, Calls, Signature, Called by, Signature (+21 more)

### Community 216 - "notebook.md"
Cohesion: 0.05
Nodes (27): Signature, Signature, Signature, Signature, Signature, Signature, Called by, Signature (+19 more)

### Community 217 - "llama_cpp_download.md"
Cohesion: 0.04
Nodes (37): Signature, Signature, Signature, Signature, Signature, Calls, Signature, Signature (+29 more)

### Community 218 - "Architecture Drift Check"
Cohesion: 0.50
Nodes (3): Architecture Drift Check, Core Components (ARCHITECTURE.md §3) still present in the graph, Top god nodes (GRAPH_REPORT.md) mentioned in ARCHITECTURE.md

### Community 219 - "plan_mode_integration_test.md"
Cohesion: 0.07
Nodes (30): Called by, Calls, Signature, Called by, Calls, Signature, Called by, Calls (+22 more)

### Community 220 - "provider/trait.md"
Cohesion: 0.06
Nodes (22): Signature, Signature, Signature, Signature, Signature, Signature, Signature, Signature (+14 more)

### Community 221 - "tools/agent.md"
Cohesion: 0.03
Nodes (47): Signature, Signature, Signature, Calls, Signature, Called by, Signature, Signature (+39 more)

### Community 222 - "classes/index.md"
Cohesion: 0.02
Nodes (67): Classes, Signature, Signature, Signature, Signature, Signature, Signature, Signature (+59 more)

### Community 223 - "handle_plan_key.md"
Cohesion: 0.07
Nodes (23): Called by, Calls, Signature, Called by, Calls, Signature, Called by, Calls (+15 more)

### Community 224 - "strata_real_test.md"
Cohesion: 0.03
Nodes (54): Called by, Calls, Signature, Called by, Signature, Called by, Signature, Calls (+46 more)

### Community 225 - "highlight.md"
Cohesion: 0.07
Nodes (25): Called by, Signature, Called by, Calls, Signature, Called by, Calls, Signature (+17 more)

### Community 226 - "llama_cpp.rs"
Cohesion: 0.06
Nodes (48): bash_tool(), build_grammar_env(), build_prompt(), build_sampler(), build_sampler_seed_offset_changes_the_resolved_seed(), decode_one_more(), DEFAULT_MAX_TOKENS, dispatch_job() (+40 more)

### Community 227 - "router.md"
Cohesion: 0.10
Nodes (15): Signature, Signature, Signature, Called by, Calls, Signature, Called by, Signature (+7 more)

### Community 228 - "ToolExecutionContext/with_working_directory.md"
Cohesion: 0.05
Nodes (37): Signature, Called by, Signature, Calls, Signature, Calls, Signature, Calls (+29 more)

### Community 229 - "pdf_context.md"
Cohesion: 0.06
Nodes (28): Called by, Calls, Signature, Calls, Signature, Calls, Signature, Calls (+20 more)

### Community 230 - "MemoryStore/all.md"
Cohesion: 0.08
Nodes (18): Calls, Signature, Calls, Signature, Calls, Signature, Called by, Calls (+10 more)

### Community 231 - "render_help.md"
Cohesion: 0.06
Nodes (29): Called by, Signature, Called by, Calls, Signature, Called by, Calls, Signature (+21 more)

### Community 232 - "services/plan.md"
Cohesion: 0.04
Nodes (42): Signature, Called by, Signature, Called by, Calls, Signature, Called by, Calls (+34 more)

### Community 233 - "SessionService"
Cohesion: 0.18
Nodes (13): SessionListOptions, create_test_service(), SessionService, test_archive_unarchive_session(), test_count_sessions(), test_create_session(), test_delete_session(), test_get_most_recent_session() (+5 more)

### Community 234 - "ollama_models.md"
Cohesion: 0.06
Nodes (22): Signature, Signature, Signature, Called by, Signature, Calls, Signature, Signature (+14 more)

### Community 235 - "tools/read.md"
Cohesion: 0.05
Nodes (30): Signature, Called by, Calls, Signature, Signature, Signature, Called by, Calls (+22 more)

### Community 236 - "services.md"
Cohesion: 0.07
Nodes (24): Signature, Signature, Called by, Calls, Signature, Called by, Signature, Called by (+16 more)

### Community 237 - "ollama_download.md"
Cohesion: 0.06
Nodes (22): Signature, Signature, Signature, Called by, Calls, Calls, Signature, Calls (+14 more)

### Community 238 - "plan_tool.md"
Cohesion: 0.06
Nodes (20): Signature, Signature, Calls, Signature, Calls, Signature, Signature, Signature (+12 more)

### Community 240 - "CLAUDE.md"
Cohesion: 0.17
Nodes (10): Architecture, Commands, Configuration, Conventions, Database and migrations, Memory, One request, end to end, Other subsystems (+2 more)

### Community 242 - "credentials.rs"
Cohesion: 0.07
Nodes (39): blank_values_fall_through(), builtin_entries_match_keyring_set(), builtin_specs(), capture_logs(), debug_and_describe_are_redacted(), FakeLookup, key(), KeyLookup (+31 more)

### Community 243 - "logging.md"
Cohesion: 0.06
Nodes (29): Signature, Signature, Called by, Signature, Called by, Calls, Signature, Called by (+21 more)

### Community 244 - "semantic.md"
Cohesion: 0.12
Nodes (13): Called by, Signature, Called by, Calls, Signature, Called by, Calls, Signature (+5 more)

### Community 245 - "render_model_info.md"
Cohesion: 0.04
Nodes (35): Called by, Signature, Called by, Signature, Calls, Signature, Called by, Signature (+27 more)

### Community 246 - "file_read_cache.md"
Cohesion: 0.06
Nodes (32): Signature, Signature, Signature, Calls, Signature, Calls, Signature, Calls (+24 more)

### Community 247 - "glob.md"
Cohesion: 0.06
Nodes (24): Signature, Signature, Calls, Signature, Signature, Signature, Called by, Calls (+16 more)

### Community 248 - "tui/app.md"
Cohesion: 0.02
Nodes (51): Signature, Signature, Signature, Signature, Signature, Called by, Signature, Signature (+43 more)

### Community 249 - "http.md"
Cohesion: 0.07
Nodes (16): Signature, Signature, Signature, Signature, Signature, Signature, Signature, Signature (+8 more)

### Community 250 - "grep.md"
Cohesion: 0.05
Nodes (26): Signature, Signature, Called by, Calls, Signature, Signature, Signature, Signature (+18 more)

### Community 251 - "llama_cpp_models.rs"
Cohesion: 0.04
Nodes (100): available_space_at(), available_space_at_a_real_directory_returns_a_plausible_value_or_none(), available_space_at_walks_up_to_the_nearest_existing_ancestor(), best_fitting_model(), best_fitting_model_is_none_for_an_empty_list(), best_fitting_model_is_none_when_nothing_fits(), best_fitting_model_picks_the_largest_that_fits_or_is_tight(), check_disk_space() (+92 more)

### Community 252 - "tool_call_recovery.rs"
Cohesion: 0.17
Nodes (26): bash_tool(), brace_depth_at(), commits_to_an_offered_tool_call(), commits_to_an_offered_tool_call_accepts_the_top_level_name_after_other_keys(), commits_to_an_offered_tool_call_does_not_scan_past_the_window(), commits_to_an_offered_tool_call_recognizes_compact_and_spaced_name_keys(), commits_to_an_offered_tool_call_rejects_a_fenced_block(), commits_to_an_offered_tool_call_rejects_a_nested_name_field() (+18 more)

### Community 253 - "ask_user.md"
Cohesion: 0.07
Nodes (16): Signature, Signature, Signature, Signature, Signature, Signature, Signature, Signature (+8 more)

### Community 255 - "doc_parser.md"
Cohesion: 0.10
Nodes (11): Signature, Signature, Signature, Signature, Signature, Signature, Signature, Signature (+3 more)

### Community 257 - "ls.md"
Cohesion: 0.07
Nodes (22): Signature, Signature, Calls, Signature, Called by, Calls, Signature, Signature (+14 more)

### Community 258 - "forget_memory.md"
Cohesion: 0.04
Nodes (32): Signature, Signature, Calls, Signature, Called by, Signature, Signature, Signature (+24 more)

### Community 259 - "open.md"
Cohesion: 0.08
Nodes (20): Calls, Signature, Calls, Signature, Calls, Signature, Calls, Signature (+12 more)

### Community 260 - "agent/context.md"
Cohesion: 0.02
Nodes (101): Signature, Signature, Called by, Calls, Called by, Calls, Signature, Signature (+93 more)

### Community 269 - "OllamaStreamState/on_chunk.md"
Cohesion: 0.08
Nodes (26): Calls, Signature, Called by, Signature, Calls, Signature, Called by, Calls (+18 more)

### Community 382 - "sandbox.rs"
Cohesion: 0.08
Nodes (36): absolute_path_outside_root_denied(), absolute_path_to_nonexistent_file_in_subdir_allowed(), absolute_path_to_nonexistent_file_inside_root_allowed(), absolute_path_to_nonexistent_file_outside_root_still_denied(), absolute_path_to_nonexistent_file_through_a_symlinked_root_allowed(), AllowAll, AllowToolRule, and_policy_denies_trusted_command_that_a_later_rule_rejects() (+28 more)

### Community 398 - "MemoryStore/recall.md"
Cohesion: 0.04
Nodes (40): Called by, Calls, Signature, Calls, Signature, Calls, Signature, Calls (+32 more)

### Community 411 - "secret_scan.rs"
Cohesion: 0.18
Nodes (21): commit_hashes_and_uuids_pass(), COMPILED, detects_a_high_entropy_token(), detects_a_jwt(), detects_a_private_key_header(), detects_an_aws_access_key(), detects_authorization_and_cookie_headers(), detects_credentials_in_a_url() (+13 more)

### Community 412 - "services/file.md"
Cohesion: 0.02
Nodes (100): Called by, Calls, Signature, Called by, Calls, Signature, Called by, Calls (+92 more)

### Community 413 - "repository/memory.md"
Cohesion: 0.02
Nodes (118): Signature, Signature, Called by, Calls, Signature, Called by, Signature, Called by (+110 more)

### Community 414 - "VectorIndex/contains.md"
Cohesion: 0.04
Nodes (48): Calls, Signature, Called by, Calls, Calls, Signature, Calls, Signature (+40 more)

### Community 415 - "render_approval.md"
Cohesion: 0.07
Nodes (21): Called by, Signature, Called by, Signature, Called by, Signature, Called by, Calls (+13 more)

### Community 416 - "with"
Cohesion: 0.05
Nodes (52): name, runs-on, steps, strategy, name, runs-on, steps, name (+44 more)

### Community 417 - "search_memory.md"
Cohesion: 0.05
Nodes (22): Signature, Signature, Signature, Calls, Signature, Calls, Signature, Calls (+14 more)

### Community 418 - "ollama_provider_from_config.md"
Cohesion: 0.04
Nodes (42): Called by, Calls, Signature, Calls, Signature, Called by, Calls, Signature (+34 more)

### Community 419 - "OpenAIProvider"
Cohesion: 0.08
Nodes (14): AuthStyle, ApiKeyHeader, Bearer, default_auth_style_still_sends_bearer(), OpenAIProvider, test_calculate_cost(), test_calculate_cost_current_models_are_not_free(), test_calculate_cost_unknown_model_returns_zero() (+6 more)

### Community 420 - "Config/load.md"
Cohesion: 0.05
Nodes (32): Called by, Calls, Signature, Called by, Calls, Signature, Called by, Calls (+24 more)

### Community 421 - "project_memory.md"
Cohesion: 0.03
Nodes (58): Signature, Calls, Signature, Called by, Calls, Signature, Calls, Signature (+50 more)

### Community 422 - "llama_cpp.md"
Cohesion: 0.04
Nodes (25): Signature, Signature, Signature, Signature, Signature, Signature, Signature, Signature (+17 more)

### Community 423 - "coalesce_input.md"
Cohesion: 0.04
Nodes (42): Calls, Signature, Calls, Signature, Calls, Signature, Called by, Calls (+34 more)

### Community 424 - "provider/retry.md"
Cohesion: 0.07
Nodes (20): Signature, Called by, Calls, Signature, Called by, Signature, Signature, Signature (+12 more)

### Community 425 - "PlanTaskStatus/parse.md"
Cohesion: 0.06
Nodes (27): Signature, Calls, Signature, Calls, Signature, Calls, Signature, Calls (+19 more)

### Community 426 - "AgentService/new.md"
Cohesion: 0.03
Nodes (134): Calls, Signature, Calls, Signature, Calls, Signature, Calls, Signature (+126 more)

### Community 427 - "keyring_report.md"
Cohesion: 0.07
Nodes (23): Called by, Calls, Signature, Calls, Signature, Called by, Calls, Signature (+15 more)

### Community 428 - "failed_task_stores_error_without_completion_timestamp.md"
Cohesion: 0.05
Nodes (36): Called by, Calls, Signature, Called by, Calls, Signature, Called by, Signature (+28 more)

### Community 429 - "pathbuf"
Cohesion: 0.15
Nodes (9): a_listing_within_the_limit_has_no_note(), DEFAULT_MAX_DEPTH, ls(), LsInput, LsTool, max_depth_is_followed_and_capped(), MAX_DEPTH_LIMIT, nested() (+1 more)

### Community 430 - "repo_with_projects.md"
Cohesion: 0.07
Nodes (37): Called by, Calls, Signature, Calls, Signature, Calls, Signature, Calls (+29 more)

### Community 431 - "qwen.md"
Cohesion: 0.01
Nodes (115): Signature, Signature, Signature, Signature, Signature, Signature, Signature, Signature (+107 more)

### Community 432 - "identify.md"
Cohesion: 0.02
Nodes (87): Signature, Called by, Calls, Signature, Called by, Calls, Signature, Called by (+79 more)

### Community 433 - "interfaces/index.md"
Cohesion: 0.08
Nodes (14): Interfaces, Signature, Signature, Signature, Signature, Signature, Signature, Signature (+6 more)

### Community 434 - "registry.rs"
Cohesion: 0.10
Nodes (25): an_exact_match_wins_over_an_alias_entry(), execute_evaluates_policy_against_the_canonical_name_not_the_alias(), execute_reports_not_found_using_the_original_unresolved_name(), execute_resolves_an_alias_name_to_the_registered_tool(), get_resolves_a_known_alias_to_the_registered_canonical_tool(), has_tool_is_false_for_an_alias_whose_target_is_not_registered(), INPUT_PREVIEW_CHARS, is_denied_follows_the_policy_through_aliases() (+17 more)

### Community 435 - "code_exec.md"
Cohesion: 0.09
Nodes (13): Signature, Signature, Signature, Signature, Signature, Signature, Signature, Calls (+5 more)

### Community 436 - "vector_index.md"
Cohesion: 0.06
Nodes (33): Signature, Calls, Signature, Calls, Signature, Calls, Signature, Calls (+25 more)

### Community 437 - "create_provider.md"
Cohesion: 0.05
Nodes (31): Calls, Signature, Called by, Calls, Signature, Called by, Calls, Signature (+23 more)

### Community 438 - "Commands"
Cohesion: 0.04
Nodes (45): Cli, cmd_logs(), Commands, AutoPlan, Chat, Config, Db, Init (+37 more)

### Community 439 - "event_sender.md"
Cohesion: 0.04
Nodes (36): Called by, Calls, Signature, Called by, Calls, Signature, Called by, Calls (+28 more)

### Community 440 - "parse_markdown.md"
Cohesion: 0.06
Nodes (29): Signature, Called by, Signature, Called by, Signature, Called by, Signature, Called by (+21 more)

### Community 441 - "arc"
Cohesion: 0.07
Nodes (31): an_episode_only_at_session_end_and_only_one(), build_prompt(), Candidate, check(), CODE_OMIT_LINES, extraction_runs_after_enough_messages_or_at_session_end(), invalid_candidates_are_dropped_one_by_one(), long_code_is_omitted_and_short_code_is_kept() (+23 more)

### Community 442 - "tool_call_from_content.md"
Cohesion: 0.07
Nodes (20): Called by, Calls, Signature, Calls, Signature, Calls, Signature, Called by (+12 more)

### Community 443 - "override_default_model.md"
Cohesion: 0.08
Nodes (17): Calls, Signature, Calls, Signature, Calls, Signature, Calls, Signature (+9 more)

### Community 444 - "parse_markdown"
Cohesion: 0.12
Nodes (19): last_code_block(), last_code_block_extracts_fenced_content(), last_code_block_returns_none_without_any_code(), last_code_block_returns_the_last_of_multiple_blocks(), markdown_escapes_backslash_before_punctuation(), MarkdownRenderer, parse_markdown(), parse_plain_text() (+11 more)

### Community 445 - "try_create_gemini.md"
Cohesion: 0.25
Nodes (6): Called by, Calls, Signature, Called by, Calls, Signature

### Community 446 - "last_code_block.md"
Cohesion: 0.15
Nodes (9): Called by, Calls, Calls, Signature, Calls, Signature, Calls, Signature (+1 more)

### Community 447 - "switch_provider_to_ollama_model.md"
Cohesion: 0.07
Nodes (20): Called by, Signature, Called by, Signature, Called by, Calls, Signature, Called by (+12 more)

### Community 448 - "id_for_root.md"
Cohesion: 0.05
Nodes (34): Called by, Signature, Called by, Calls, Signature, Called by, Signature, Called by (+26 more)

### Community 449 - "config/openai_compatible.md"
Cohesion: 0.05
Nodes (29): Signature, Signature, Signature, Signature, Called by, Signature, Called by, Signature (+21 more)

### Community 450 - "configure_qwen.md"
Cohesion: 0.05
Nodes (32): Calls, Signature, Called by, Calls, Calls, Signature, Calls, Signature (+24 more)

### Community 451 - "spawn_context_discovery.md"
Cohesion: 0.29
Nodes (5): Called by, Signature, Called by, Calls, Signature

### Community 452 - "tui/render.md"
Cohesion: 0.05
Nodes (25): Signature, Signature, Calls, Signature, Signature, Signature, Signature, Signature (+17 more)

### Community 453 - "`llama-cpp-2` Integration Plan"
Cohesion: 0.06
Nodes (32): 0.0 Implementation status (honest, updated as phases land), 0.1 Go/No-Go status inherited from the prior feasibility study, 0. Summary for reviewers, 10. Open questions to settle before implementation, 11. What does NOT change, 12. Test plan, 13. Phasing, 1. Objective (+24 more)

### Community 454 - "Spécification d'évaluation : chargement direct de modèles GGUF via `llama-cpp-2`"
Cohesion: 0.07
Nodes (28): 0. Résumé exécutif, 1. Contexte : pourquoi cette évaluation, 2.1 Composition et provenance, 2.2 Licence, 2.3 Maturité, 2.4 Fonctionnalités couvertes (features Cargo), 2. `llama-cpp-2` : ce que c'est, 3. Alignement avec l'architecture Crustly actuelle (+20 more)

### Community 455 - "Stratégie de différenciation : Crustly face à OpenCode"
Cohesion: 0.11
Nodes (18): 0. Résumé exécutif, 1.1 Échelle et modèle, 1.2 Architecture, 1.3 Fonctionnalités notables, 1.4 Modèle de permissions et de sécurité — le point le plus important pour cette étude, 1. Profil concurrentiel : OpenCode, 2. Ce que Crustly ne doit pas chasser (anti-objectifs), 3.1 Efficacité ressources — mesurable, pas seulement revendiquée (+10 more)

### Community 456 - "⚙️ Using Crustly with llama.cpp (in-process, no server)"
Cohesion: 0.09
Nodes (22): A crash takes down the whole Crustly process, `--best-fit`: which model already on disk should I actually run?, Build fails with a cmake/compiler error, Build requirements (read this before enabling), Configuration, `crustly llama-cpp doctor`, Getting a model, GPU acceleration (+14 more)

### Community 457 - "list_all_local_models.md"
Cohesion: 0.07
Nodes (19): Called by, Calls, Calls, Signature, Calls, Signature, Calls, Signature (+11 more)

### Community 458 - "check_path.md"
Cohesion: 0.09
Nodes (15): Calls, Signature, Calls, Signature, Calls, Signature, Calls, Signature (+7 more)

### Community 459 - "handle_memory_key.md"
Cohesion: 0.05
Nodes (35): Called by, Calls, Signature, Called by, Calls, Signature, Called by, Calls (+27 more)

### Community 460 - "TuiEvent"
Cohesion: 0.05
Nodes (40): EventHandler, is_text_press(), read_terminal_events(), test_event_handler_creation(), ToolApprovalResponse, TuiEvent, AgentProcessing, Error (+32 more)

### Community 461 - "aliases.md"
Cohesion: 0.11
Nodes (11): Signature, Signature, Signature, Calls, Signature, Signature, Signature, Signature (+3 more)

### Community 462 - "project_memory.rs"
Cohesion: 0.14
Nodes (25): append_progress(), call_target(), first_line(), load_project_notes(), log_entry(), long_requests_keep_the_first_calls_and_count_the_rest(), MAX_PROGRESS_BYTES, MIN_FILE_BUDGET (+17 more)

### Community 463 - "build_memory_store.md"
Cohesion: 0.10
Nodes (15): Called by, Calls, Signature, Called by, Calls, Signature, Called by, Signature (+7 more)

### Community 464 - "logo.md"
Cohesion: 0.11
Nodes (15): Called by, Signature, Called by, Signature, Called by, Signature, Called by, Signature (+7 more)

### Community 465 - "parse_plain_text.md"
Cohesion: 0.12
Nodes (12): Calls, Signature, Called by, Signature, Calls, Signature, Calls, Signature (+4 more)

### Community 466 - "render_chat.md"
Cohesion: 0.06
Nodes (26): Called by, Calls, Signature, Called by, Signature, Called by, Signature, Called by (+18 more)

### Community 467 - "llama_cpp_grammar.rs"
Cohesion: 0.30
Nodes (10): bash_tool(), build_parser_factory(), build_tool_call_sampler(), each_variant_pins_the_tool_name_and_embeds_its_input_schema(), empty_tool_list_produces_an_empty_oneof(), one_factory_builds_multiple_independent_grammars(), read_tool(), schema_compiles_into_a_working_sampler() (+2 more)

### Community 468 - "src/app.md"
Cohesion: 0.17
Nodes (7): Signature, Signature, Signature, Signature, Contains, Imports, Member of

### Community 469 - "parallel_tool_dispatch.md"
Cohesion: 0.15
Nodes (11): Calls, Signature, Called by, Signature, Called by, Signature, Called by, Signature (+3 more)

### Community 470 - "put_embedding.md"
Cohesion: 0.07
Nodes (26): Called by, Calls, Signature, Called by, Calls, Signature, Calls, Signature (+18 more)

### Community 471 - "find.md"
Cohesion: 0.09
Nodes (17): Called by, Calls, Signature, Called by, Signature, Called by, Calls, Calls (+9 more)

### Community 472 - "recall.rs"
Cohesion: 0.07
Nodes (52): describe(), result_line(), SearchScope, All, Global, Project, Memory, a_memory_cannot_close_the_block_early() (+44 more)

### Community 473 - "memory/code_knowledge.md"
Cohesion: 0.05
Nodes (29): Signature, Signature, Signature, Signature, Calls, Signature, Signature, Signature (+21 more)

### Community 474 - "semantic.rs"
Cohesion: 0.05
Nodes (61): an_unreachable_server_is_a_transport_error(), check_settings(), client(), configured_prefixes_override_the_built_in_ones(), Embedder, EmbedError, BadResponse, Config (+53 more)

### Community 475 - "pdf_context.rs"
Cohesion: 0.25
Nodes (12): augment_message_with_pdf(), augment_returns_original_on_extraction_failure(), augment_returns_original_when_no_pdf(), case_insensitive_extension(), detects_absolute_pdf_token(), detects_relative_pdf_token(), extract_pdf_text(), looks_like_pdf_path() (+4 more)

### Community 476 - "Crustly Performance Improvement Plan"
Cohesion: 0.12
Nodes (15): 1.1 Expose the local-inference knobs that actually move throughput, 1.2 Reconcile Crabrace's documented role with what it actually does, 1.3 Tokenizer-accuracy check for compaction timing, 2.1 Stop deep-cloning the full message history on every tool-loop iteration, 2.2 Real incremental streaming for Ollama instead of buffer-then-replay, 2.3 Avoid re-parsing the entire response as markdown on every redraw, 2.4 Stop reloading and re-tokenizing full session history every turn, Crustly Performance Improvement Plan (+7 more)

### Community 477 - "utils/retry.md"
Cohesion: 0.04
Nodes (34): Signature, Signature, Called by, Calls, Signature, Signature, Called by, Signature (+26 more)

### Community 478 - "transfer.md"
Cohesion: 0.05
Nodes (31): Signature, Signature, Signature, Signature, Signature, Calls, Signature, Called by (+23 more)

### Community 479 - "http.rs"
Cohesion: 0.13
Nodes (6): execute_denies_cloud_metadata_endpoint(), execute_denies_loopback_address(), HttpClientTool, HttpInput, parse_method(), guard()

### Community 480 - "App"
Cohesion: 0.15
Nodes (35): chat_block(), elapsed_time_reads_naturally(), fit_scroll(), format_elapsed(), input_box_height(), llama_cpp_hardware_line(), provider_icon(), render() (+27 more)

### Community 481 - "strata_real_test.rs"
Cohesion: 0.10
Nodes (32): Signature, Signature, Signature, Signature, ContentDelta, InputJsonDelta, TextDelta, ThinkingDelta (+24 more)

### Community 482 - "App/provider_name.md"
Cohesion: 0.11
Nodes (13): Called by, Calls, Signature, Called by, Calls, Signature, Called by, Calls (+5 more)

### Community 483 - "paths.md"
Cohesion: 0.06
Nodes (29): Called by, Calls, Signature, Calls, Signature, Calls, Signature, Called by (+21 more)

### Community 484 - "flush_current_line.md"
Cohesion: 0.11
Nodes (15): Called by, Calls, Signature, Called by, Calls, Signature, Called by, Calls (+7 more)

### Community 485 - "render_message_lines.md"
Cohesion: 0.10
Nodes (14): Called by, Signature, Calls, Signature, Called by, Calls, Signature, Called by (+6 more)

### Community 486 - "render_model_download.md"
Cohesion: 0.15
Nodes (9): Called by, Calls, Called by, Signature, Called by, Signature, Called by, Signature (+1 more)

### Community 487 - "agent/compaction.rs"
Cohesion: 0.13
Nodes (28): SqlitePool, compact(), compact_keeping(), compaction_atomicity_db_failure_leaves_context_unchanged(), compaction_integration_preserves_last_10_turns(), compaction_never_splits_a_tool_use_result_pair(), compaction_of_one_long_request_keeps_the_task_and_latest_rounds(), compaction_refuses_when_nothing_would_be_dropped() (+20 more)

### Community 488 - "anchors_are_replaced_listed_and_deleted_with_their_memory.md"
Cohesion: 0.10
Nodes (16): Called by, Calls, Signature, Called by, Signature, Calls, Signature, Calls (+8 more)

### Community 489 - "DocParserTool/tool/execute.md"
Cohesion: 0.12
Nodes (11): Called by, Signature, Called by, Signature, Called by, Calls, Signature, Calls (+3 more)

### Community 490 - "llama_cpp_model_lines.md"
Cohesion: 0.06
Nodes (27): Called by, Calls, Signature, Signature, Called by, Signature, Called by, Calls (+19 more)

### Community 491 - "ContentBlock"
Cohesion: 0.06
Nodes (39): ToolCallRecord, apply_streamed_tool_input(), is_parallelizable(), loop_detection_recovery_message_logic(), MAX_OVERFLOW_RETRIES, plan_completion_gate_decision_matrix(), plan_completion_rejection(), a_path_memory_cannot_close_the_notes_block() (+31 more)

### Community 492 - "memory/anchors.md"
Cohesion: 0.06
Nodes (31): Signature, Signature, Called by, Calls, Signature, Called by, Calls, Signature (+23 more)

### Community 494 - "handle_end_tag.md"
Cohesion: 0.13
Nodes (11): Called by, Calls, Signature, Called by, Calls, Signature, Called by, Signature (+3 more)

### Community 495 - "render_plan.md"
Cohesion: 0.18
Nodes (8): Called by, Calls, Called by, Calls, Signature, Called by, Signature, Signature

### Community 496 - "provider/error.md"
Cohesion: 0.06
Nodes (24): Signature, Signature, Calls, Signature, Called by, Calls, Signature, Called by (+16 more)

### Community 497 - "memory_extraction_test.rs"
Cohesion: 0.19
Nodes (27): a_candidate_with_an_unknown_scope_is_dropped(), a_long_backlog_is_read_over_several_runs(), a_range_the_provider_always_fails_on_is_skipped_after_three_tries(), a_run_saves_what_the_model_proposes_and_moves_the_watermark(), a_session_end_run_over_a_long_backlog_reads_the_newest_turns(), a_session_end_run_writes_an_episode_that_starts_the_next_session(), an_approved_correction_supersedes_the_memory_it_corrects(), an_episode_in_recent_work_is_not_listed_twice() (+19 more)

### Community 498 - "FailoverProvider"
Cohesion: 0.14
Nodes (5): FailoverProvider, ModelRecorder, test_failover_all_fail_returns_last_error(), test_failover_on_rate_limit_tries_next_provider(), test_failover_sends_the_secondary_its_own_model()

### Community 499 - "plan_from_db.md"
Cohesion: 0.10
Nodes (16): Called by, Calls, Signature, Called by, Calls, Signature, Called by, Calls (+8 more)

### Community 500 - "4. Architecture"
Cohesion: 0.14
Nodes (14): 4.0 Codebase precedents (confirmed via `docs/graph/graph.json` and `knowledge/`), 4.10.1 Knowledge-graph staleness note (methodology, not a code issue), 4.10 Compatibility with `ModelRouter` / prompt-tier auto-routing, 4.11 Process isolation & security surface, 4.1 Dependencies (`Cargo.toml`), 4.2 Build requirements (must be documented, not hidden), 4.3 New module: `src/llm/provider/llama_cpp.rs`, 4.4 Why a dedicated worker thread, not `spawn_blocking` per request (+6 more)

### Community 501 - "build.md"
Cohesion: 0.05
Nodes (31): Called by, Calls, Signature, Called by, Signature, Called by, Signature, Called by (+23 more)

### Community 502 - "memory_test.md"
Cohesion: 0.09
Nodes (22): Calls, Signature, Calls, Signature, Calls, Signature, Called by, Signature (+14 more)

### Community 503 - "Interfaces"
Cohesion: 0.15
Nodes (12): Contents, crustly, Documentation, Interfaces, Packages, PermissionPolicy, PoolExt, Provider (+4 more)

### Community 504 - "schema_check.md"
Cohesion: 0.04
Nodes (39): Signature, Called by, Calls, Signature, Called by, Signature, Called by, Signature (+31 more)

### Community 505 - "VectorIndex"
Cohesion: 0.11
Nodes (22): decode(), decode_refuses_a_length_that_does_not_match(), encode(), encode_then_decode_round_trips_exactly(), encoding_is_little_endian(), insert_replaces_and_remove_deletes(), search_drops_hits_below_the_threshold(), search_returns_the_most_similar_first_and_respects_k() (+14 more)

### Community 506 - "tools/context.md"
Cohesion: 0.05
Nodes (24): Signature, Signature, Signature, Signature, Signature, Called by, Calls, Signature (+16 more)

### Community 507 - "list_skills.md"
Cohesion: 0.09
Nodes (15): Called by, Calls, Calls, Signature, Calls, Signature, Calls, Signature (+7 more)

### Community 508 - "grep.rs"
Cohesion: 0.16
Nodes (7): collect_searchable_files(), GrepInput, GrepTool, test_grep_accepts_glob_alias_for_file_pattern(), test_pattern_is_regex_by_default(), test_regex_false_still_searches_literally(), test_search_respects_gitignore()

### Community 509 - "llama_cpp_grammar.md"
Cohesion: 0.07
Nodes (24): Calls, Signature, Signature, Called by, Signature, Called by, Calls, Signature (+16 more)

### Community 510 - "from_layers.md"
Cohesion: 0.07
Nodes (24): Called by, Signature, Called by, Calls, Signature, Called by, Signature, Called by (+16 more)

### Community 511 - "LLMRequest"
Cohesion: 0.02
Nodes (27): drain_stream_assembles_anthropic_tool_input_from_json_deltas(), drain_stream_to_response(), drain_stream_to_response_carries_perf_metrics_through(), final_text_falls_back_to_thinking_when_there_is_no_visible_text(), final_text_of_an_empty_response_is_empty(), final_text_prefers_visible_text_and_keeps_thinking_separate(), FinalText, GatedProvider (+19 more)

### Community 512 - "crabrace.md"
Cohesion: 0.10
Nodes (16): Signature, Called by, Calls, Signature, Called by, Signature, Called by, Signature (+8 more)

### Community 513 - "save_memory.rs"
Cohesion: 0.13
Nodes (21): append_fact(), append_fact_adds_header_to_a_file_that_lacks_one(), context(), database_replace_with_an_unknown_id_is_an_error(), database_save_can_be_global_with_a_category(), database_save_is_stored_announced_and_not_written_to_the_file(), database_save_refuses_episodes_bad_expiry_and_secrets(), db_context() (+13 more)

### Community 514 - "memory/recall.md"
Cohesion: 0.09
Nodes (15): Called by, Calls, Signature, Calls, Signature, Calls, Signature, Calls (+7 more)

### Community 515 - "PathBoundaryRule/permissionpolicy/evaluate.md"
Cohesion: 0.12
Nodes (13): Calls, Signature, Called by, Signature, Calls, Signature, Called by, Calls (+5 more)

### Community 516 - "OllamaProvider"
Cohesion: 0.12
Nodes (9): context_window_reflects_the_per_model_num_ctx_that_is_actually_requested(), ModelOverrides, OllamaProvider, overrides_for_returns_provider_defaults_when_no_per_model_map(), parse_keep_alive(), per_model_override_falls_back_field_by_field(), per_model_override_wins_over_provider_default_for_that_model(), test_context_window_default_and_custom() (+1 more)

### Community 517 - "test_task_state_transitions.md"
Cohesion: 0.22
Nodes (6): Calls, Signature, Called by, Signature, Called by, Signature

### Community 518 - "CodeKnowledge"
Cohesion: 0.15
Nodes (5): CodeKnowledge, Connector, Detection, Available, Off

### Community 519 - "classify_tier.md"
Cohesion: 0.13
Nodes (12): Called by, Calls, Signature, Calls, Signature, Calls, Signature, Calls (+4 more)

### Community 520 - "memory_code_knowledge_test.md"
Cohesion: 0.05
Nodes (32): Signature, Signature, Signature, Called by, Calls, Signature, Calls, Signature (+24 more)

### Community 521 - "exists.md"
Cohesion: 0.05
Nodes (30): Signature, Called by, Calls, Signature, Calls, Signature, Calls, Signature (+22 more)

### Community 522 - "plan_autorun_test.md"
Cohesion: 0.07
Nodes (24): Calls, Signature, Called by, Signature, Called by, Signature, Called by, Signature (+16 more)

### Community 523 - "v0.5.2 — Local-Model Reliability & Per-Model Tuning"
Cohesion: 0.18
Nodes (11): Approval That Means Yes, Bug Fixes, Earned Task Completion, `--model` CLI Flag, Per-Model Ollama Settings, Per-Model `think` Control, Qwen3-Coder-Next & Qwen3.6-27B Support, Reasoning-Only Answers Surfaced, Not Blank (+3 more)

### Community 524 - "🔒 Crustly's Security & Permission Model"
Cohesion: 0.17
Nodes (11): Bash command allowlisting — resistant to operator smuggling, Configuration, 🔒 Crustly's Security & Permission Model, How this compares to other terminal AI agents, Path boundary enforcement, Plan Mode approval gating, The built-in rules, The core idea: a composable policy engine, not a single on/off switch (+3 more)

### Community 525 - "code_knowledge.rs"
Cohesion: 0.11
Nodes (24): a_bundle_is_found_through_okf_toml_or_knowledge(), a_plain_word_needs_its_type_and_a_type_name_does_not(), a_qualified_name_keeps_its_type(), backticked_snake_and_camel_names_are_found(), bundle_dir(), capabilities_need_json_and_the_file_relation(), check_capabilities(), commands_paths_and_common_words_are_left_out() (+16 more)

### Community 526 - "MemoryCommands"
Cohesion: 0.11
Nodes (19): MemoryCommands, Add, Anchors, Approve, Consolidate, Edit, Export, Forget (+11 more)

### Community 527 - "capability.rs"
Cohesion: 0.12
Nodes (15): a_new_fingerprint_forgets_what_the_old_one_taught(), a_server_without_template_caps_knows_nothing(), Cap, Declared, Detected, Unknown, Verified, Capabilities (+7 more)

### Community 528 - "ToolCacheConfig/default/default.md"
Cohesion: 0.12
Nodes (11): Called by, Signature, Called by, Signature, Called by, Signature, Called by, Signature (+3 more)

### Community 529 - "ROADMAP.md"
Cohesion: 0.16
Nodes (5): 0005. In-process llama.cpp provider: one dedicated OS worker thread per model, Consequences, Context, Decision, ollama-rs Integration Plan

### Community 530 - "src/error.md"
Cohesion: 0.20
Nodes (6): Signature, Signature, Signature, Contains, Imports, Member of

### Community 531 - "to_policy.md"
Cohesion: 0.20
Nodes (7): Calls, Signature, Calls, Signature, Called by, Calls, Signature

### Community 532 - "MemoryStore/set_anchors.md"
Cohesion: 0.09
Nodes (16): Called by, Calls, Signature, Called by, Calls, Signature, Called by, Calls (+8 more)

### Community 533 - "ferris.md"
Cohesion: 0.10
Nodes (17): Signature, Calls, Signature, Calls, Signature, Calls, Signature, Called by (+9 more)

### Community 534 - "real_embedder_benchmark.md"
Cohesion: 0.22
Nodes (6): Calls, Signature, Called by, Signature, Calls, Signature

### Community 535 - "is_ok.md"
Cohesion: 0.10
Nodes (14): Calls, Signature, Calls, Signature, Calls, Signature, Calls, Signature (+6 more)

### Community 536 - "llama_cpp_models.md"
Cohesion: 0.05
Nodes (26): Signature, Signature, Signature, Signature, Signature, Calls, Signature, Called by (+18 more)

### Community 537 - "parse_anthropic_sse_stream.md"
Cohesion: 0.22
Nodes (6): Called by, Signature, Calls, Signature, Calls, Signature

### Community 538 - "context_with_file.md"
Cohesion: 0.11
Nodes (13): Called by, Calls, Signature, Calls, Signature, Calls, Signature, Calls (+5 more)

### Community 539 - "utils/retry.rs"
Cohesion: 0.14
Nodes (11): retry(), retry_with_check(), RetryableError, RetryConfig, test_max_attempts_exceeded(), test_no_retry_config(), test_non_retryable_error_fails_immediately(), test_preset_configs() (+3 more)

### Community 540 - "memory_code_knowledge_test.rs"
Cohesion: 0.17
Nodes (14): a_concept_gone_from_a_newer_bundle_is_flagged_and_not_from_an_older_one(), a_memory_naming_a_function_is_anchored_to_it_and_an_ambiguous_name_is_not(), a_slow_okf_mcp_is_skipped_and_recall_still_works(), an_older_okf_mcp_turns_the_feature_off_and_recall_still_works(), Concept, concepts(), fixture(), naming_the_concept_or_a_caller_recalls_the_anchored_memory() (+6 more)

### Community 541 - "cmd_openai_compatible.md"
Cohesion: 0.10
Nodes (15): Called by, Calls, Signature, Called by, Calls, Signature, Called by, Calls (+7 more)

### Community 542 - "similarity.md"
Cohesion: 0.10
Nodes (15): Called by, Calls, Signature, Called by, Calls, Signature, Called by, Calls (+7 more)

### Community 543 - "OpenAIProvider/provider/stream.md"
Cohesion: 0.10
Nodes (15): Calls, Signature, Called by, Calls, Signature, Called by, Signature, Called by (+7 more)

### Community 544 - "OpenAIProvider/headers.md"
Cohesion: 0.10
Nodes (15): Called by, Calls, Signature, Calls, Signature, Called by, Calls, Signature (+7 more)

### Community 545 - "success.md"
Cohesion: 0.02
Nodes (74): Signature, Signature, Signature, Signature, Signature, Signature, Called by, Signature (+66 more)

### Community 546 - "memory/vector.md"
Cohesion: 0.08
Nodes (18): Signature, Called by, Calls, Signature, Signature, Called by, Signature, Calls (+10 more)

### Community 547 - "copy_last_response_to_clipboard.md"
Cohesion: 0.07
Nodes (23): Called by, Signature, Called by, Calls, Signature, Called by, Calls, Signature (+15 more)

### Community 548 - "with_context.md"
Cohesion: 0.11
Nodes (14): Calls, Signature, Calls, Signature, Called by, Calls, Calls, Signature (+6 more)

### Community 549 - "prompt_analyzer.md"
Cohesion: 0.08
Nodes (21): Signature, Called by, Calls, Signature, Calls, Signature, Calls, Signature (+13 more)

### Community 550 - "clear_input.md"
Cohesion: 0.14
Nodes (10): Called by, Signature, Called by, Calls, Signature, Called by, Calls, Signature (+2 more)

### Community 551 - "truncate_at_char_boundary.md"
Cohesion: 0.11
Nodes (11): Calls, Signature, Called by, Signature, Calls, Signature, Calls, Signature (+3 more)

### Community 552 - "compatible.md"
Cohesion: 0.10
Nodes (14): Calls, Signature, Called by, Signature, Called by, Calls, Signature, Calls (+6 more)

### Community 553 - "download_model.md"
Cohesion: 0.05
Nodes (32): Called by, Calls, Calls, Signature, Calls, Signature, Calls, Signature (+24 more)

### Community 554 - "semantic_scores.md"
Cohesion: 0.12
Nodes (12): Called by, Calls, Signature, Called by, Signature, Called by, Calls, Signature (+4 more)

### Community 555 - "read_value.md"
Cohesion: 0.08
Nodes (23): Called by, Signature, Called by, Calls, Signature, Called by, Calls, Signature (+15 more)

### Community 556 - "resolve_provider_api_keys.md"
Cohesion: 0.08
Nodes (17): Calls, Signature, Calls, Signature, Called by, Signature, Called by, Calls (+9 more)

### Community 557 - "secret_scan.md"
Cohesion: 0.09
Nodes (19): Calls, Signature, Calls, Signature, Calls, Signature, Calls, Signature (+11 more)

### Community 558 - "BashCommandAllowlist/permissionpolicy/evaluate.md"
Cohesion: 0.10
Nodes (14): Calls, Signature, Calls, Signature, Calls, Signature, Calls, Signature (+6 more)

### Community 559 - "memory_semantic_test.rs"
Cohesion: 0.27
Nodes (20): a_clear_semantic_match_beats_a_weak_keyword_match_under_a_tight_budget(), a_failed_embedding_is_retried_and_then_stored(), a_memory_is_recalled_by_meaning_without_a_shared_word(), an_approved_memory_is_embedded(), an_edited_memory_is_embedded_again_from_its_new_text(), an_unrelated_memory_below_the_threshold_is_not_recalled(), database(), FakeEmbedder (+12 more)

### Community 560 - "prefix.rs"
Cohesion: 0.13
Nodes (16): appending_messages_keeps_the_prefix(), compare(), hash_of(), PrefixChange, Extended, First, History, Model (+8 more)

### Community 561 - "SkillTool"
Cohesion: 0.12
Nodes (9): SkillSource, Builtin, File, SkillTool, test_validate_allows_namespaced_skill(), test_validate_empty_skill_name(), test_validate_rejects_dotdot_traversal(), test_validate_rejects_null_byte() (+1 more)

### Community 562 - "memory/extract.md"
Cohesion: 0.08
Nodes (14): Signature, Signature, Signature, Signature, Signature, Signature, Signature, Signature (+6 more)

### Community 563 - "approval_dialog_details_view_shows_pretty_printed_json.md"
Cohesion: 0.22
Nodes (6): Calls, Signature, Calls, Signature, Called by, Signature

### Community 564 - "PlanDocument/new.md"
Cohesion: 0.07
Nodes (20): Calls, Signature, Calls, Signature, Calls, Signature, Calls, Signature (+12 more)

### Community 565 - "run_stream.md"
Cohesion: 0.08
Nodes (19): Called by, Signature, Called by, Calls, Signature, Called by, Calls, Signature (+11 more)

### Community 566 - "best_fitting_model.md"
Cohesion: 0.07
Nodes (20): Called by, Calls, Calls, Signature, Calls, Signature, Calls, Signature (+12 more)

### Community 567 - "repository/compaction.md"
Cohesion: 0.13
Nodes (10): Signature, Signature, Called by, Calls, Signature, Called by, Signature, Contains (+2 more)

### Community 568 - "is_vision_model.md"
Cohesion: 0.13
Nodes (12): Calls, Signature, Called by, Calls, Signature, Calls, Signature, Calls (+4 more)

### Community 569 - "MCPClient/connect.md"
Cohesion: 0.13
Nodes (12): Called by, Calls, Signature, Calls, Signature, Calls, Signature, Calls (+4 more)

### Community 570 - "AppMode"
Cohesion: 0.13
Nodes (15): AppMode, Chat, FilePicker, Help, LlamaCppModelPicker, Mcp, Memory, ModelDownload (+7 more)

### Community 571 - "extract_text_from_docx_xml.md"
Cohesion: 0.14
Nodes (10): Called by, Calls, Signature, Called by, Calls, Signature, Calls, Signature (+2 more)

### Community 572 - "list_ollama_models.md"
Cohesion: 0.08
Nodes (17): Calls, Signature, Called by, Calls, Calls, Signature, Calls, Signature (+9 more)

### Community 573 - "retry_with_backoff.md"
Cohesion: 0.12
Nodes (12): Called by, Signature, Called by, Signature, Calls, Signature, Calls, Signature (+4 more)

### Community 574 - "prompt_cache.md"
Cohesion: 0.09
Nodes (18): Called by, Calls, Signature, Calls, Signature, Calls, Signature, Called by (+10 more)

### Community 575 - "memory_review_fixes_test.md"
Cohesion: 0.08
Nodes (16): Called by, Signature, Called by, Signature, Signature, Signature, Signature, Calls (+8 more)

### Community 576 - "FailoverProvider/provider/complete.md"
Cohesion: 0.09
Nodes (17): Called by, Signature, Called by, Signature, Called by, Calls, Signature, Calls (+9 more)

### Community 577 - ".extract_thinking"
Cohesion: 0.33
Nodes (4): test_sampling_defaults_qwen3_thinking(), test_thinking_extraction(), test_thinking_extraction_out_of_order_tags_does_not_panic(), test_thinking_mode_configuration()

### Community 578 - "commits_to_an_offered_tool_call.md"
Cohesion: 0.05
Nodes (32): Signature, Called by, Signature, Calls, Signature, Called by, Calls, Calls (+24 more)

### Community 579 - "tui/app/App/new.md"
Cohesion: 0.11
Nodes (12): Calls, Signature, Called by, Signature, Calls, Signature, Called by, Signature (+4 more)

### Community 580 - "services/mod.rs"
Cohesion: 0.19
Nodes (6): Pool, PoolExt, create_test_pool(), ServiceManager, test_service_context_creation(), test_service_manager_creation()

### Community 581 - "OllamaProviderConfig/default/default.md"
Cohesion: 0.15
Nodes (9): Called by, Signature, Called by, Calls, Signature, Calls, Signature, Calls (+1 more)

### Community 582 - "runtime_metrics.rs"
Cohesion: 0.15
Nodes (13): base_name(), fetch(), get_text(), impossible_prefix_counters_are_ignored(), json_metrics_are_read_by_name_at_any_depth(), MetricsUnavailable, missing_metrics_are_unknown_never_zero(), number() (+5 more)

### Community 583 - "sse.rs"
Cohesion: 0.19
Nodes (19): all(), comments_and_other_fields_produce_no_event(), crlf_and_lf_line_endings(), data(), data_without_a_space_after_the_colon(), empty_stream_has_no_items(), invalid_utf8_is_an_error_when_strict_and_replaced_when_lossy(), last_event_without_blank_line_is_flushed_at_eof() (+11 more)

### Community 584 - "runner.rs"
Cohesion: 0.08
Nodes (5): DummyProvider, run(), run_inner(), run_loop(), run_loop_exits_immediately_when_should_quit_is_set()

### Community 585 - "forget_memory.rs"
Cohesion: 0.17
Nodes (11): context(), ForgetMemoryInput, ForgetMemoryTool, forgetting_removes_the_memories_and_records_the_actor(), MAX_IDS, one_unknown_id_deletes_nothing(), resolve(), save() (+3 more)

### Community 586 - "PlanTaskStatus/parse.md"
Cohesion: 0.12
Nodes (12): Called by, Signature, Called by, Calls, Signature, Called by, Calls, Signature (+4 more)

### Community 587 - "DenyPathPrefixRule/permissionpolicy/evaluate.md"
Cohesion: 0.17
Nodes (9): Calls, Signature, Calls, Signature, Called by, Signature, Called by, Calls (+1 more)

### Community 588 - "arc"
Cohesion: 0.16
Nodes (5): AnchorHits, Drift, MemoryStore, MAX_ANCHORS, MAX_NEIGHBOUR_SOURCES

### Community 589 - "reject.md"
Cohesion: 0.33
Nodes (4): Calls, Signature, Called by, Signature

### Community 590 - "MessageRepository"
Cohesion: 0.30
Nodes (3): MessageRepository, test_message_crud(), test_message_list_by_session()

### Community 591 - "LlamaCppProvider/new.md"
Cohesion: 0.13
Nodes (11): Called by, Calls, Signature, Called by, Signature, Called by, Calls, Signature (+3 more)

### Community 592 - "identifiers.md"
Cohesion: 0.09
Nodes (17): Called by, Calls, Signature, Called by, Calls, Signature, Called by, Calls (+9 more)

### Community 593 - "parse_system_profiler_json.md"
Cohesion: 0.15
Nodes (9): Called by, Calls, Signature, Calls, Signature, Calls, Signature, Calls (+1 more)

### Community 594 - "memory/recall.md"
Cohesion: 0.17
Nodes (7): Signature, Signature, Signature, Signature, Contains, Imports, Member of

### Community 595 - "supported_languages.md"
Cohesion: 0.33
Nodes (4): Called by, Signature, Calls, Signature

### Community 596 - "LlamaCppProvider/new.md"
Cohesion: 0.12
Nodes (11): Called by, Calls, Signature, Signature, Called by, Calls, Signature, Calls (+3 more)

### Community 597 - "search_memory.rs"
Cohesion: 0.18
Nodes (10): bad_arguments_are_errors_and_search_needs_no_approval(), DEFAULT_LIMIT, finds_project_and_global_memories_by_words(), MAX_LIMIT, never_returns_another_projects_memories(), save(), scope_and_category_narrow_the_results(), SearchMemoryInput (+2 more)

### Community 598 - "consolidate.rs"
Cohesion: 0.17
Nodes (15): a_lesson_is_read_from_the_first_json_object(), a_year_unused_fact_is_stale_but_a_preference_never_is(), ConsolidationReport, episodes_expire_after_the_retention_period(), EPISODES_FOR_LESSON, EPISODES_PER_LESSON, is_expired_episode(), is_stale() (+7 more)

### Community 599 - "deadline.rs"
Cohesion: 0.15
Nodes (9): a_silent_stream_times_out(), an_active_stream_is_not_cut(), bounded(), collect_body(), drip(), idle_bytes(), missing_headers_time_out(), send_streaming() (+1 more)

### Community 600 - "benchmark-vs-opencode.sh"
Cohesion: 0.70
Nodes (4): log(), manual_timing_loop(), benchmark-vs-opencode.sh script, usage()

### Community 601 - "from_openai_response.md"
Cohesion: 0.12
Nodes (11): Calls, Signature, Called by, Calls, Signature, Called by, Signature, Called by (+3 more)

### Community 602 - "cmd_init.md"
Cohesion: 0.29
Nodes (5): Called by, Calls, Signature, Calls, Signature

### Community 603 - "gguf_metadata.md"
Cohesion: 0.10
Nodes (12): Signature, Signature, Signature, Signature, Signature, Signature, Called by, Signature (+4 more)

### Community 605 - "resolve_skill_content.md"
Cohesion: 0.12
Nodes (11): Called by, Calls, Calls, Signature, Calls, Signature, Calls, Signature (+3 more)

### Community 606 - "extract_html_title.md"
Cohesion: 0.18
Nodes (8): Called by, Calls, Signature, Called by, Calls, Signature, Calls, Signature

### Community 607 - "merged_system_prompt.md"
Cohesion: 0.10
Nodes (14): Calls, Signature, Called by, Calls, Signature, Calls, Signature, Signature (+6 more)

### Community 608 - "hardware_fit.md"
Cohesion: 0.10
Nodes (14): Called by, Calls, Signature, Calls, Signature, Calls, Signature, Calls (+6 more)

### Community 609 - "v0.5.3 — In-Process llama.cpp, GGUF Management & a Local-Model Harness"
Cohesion: 0.10
Nodes (20): A Faster, Friendlier Terminal UI, Agent Profiles, Agent Runtime and Middleware, AutoPlan Approval Gaps Closed, Compaction That Runs, Context Budget Shown, Core Tool Profile, Fallback Provider (+12 more)

### Community 610 - "try_create_openai.md"
Cohesion: 0.13
Nodes (11): Calls, Signature, Called by, Calls, Signature, Called by, Calls, Signature (+3 more)

### Community 611 - "memory_line.md"
Cohesion: 0.11
Nodes (13): Called by, Calls, Signature, Calls, Signature, Calls, Signature, Calls (+5 more)

### Community 612 - "deadline.md"
Cohesion: 0.05
Nodes (33): Calls, Signature, Calls, Signature, Called by, Signature, Called by, Calls (+25 more)

### Community 613 - "resolve_download_source.md"
Cohesion: 0.12
Nodes (12): Called by, Calls, Signature, Called by, Calls, Calls, Signature, Calls (+4 more)

### Community 614 - "DatabaseConfig/default/default.md"
Cohesion: 0.20
Nodes (7): Called by, Calls, Signature, Called by, Signature, Calls, Signature

### Community 615 - "identify"
Cohesion: 0.19
Nodes (13): as_text(), a_linked_worktree_belongs_to_the_main_repository(), a_plain_directory_is_its_own_project(), a_subdirectory_resolves_to_its_repository_root(), a_submodule_under_a_worktrees_directory_is_its_own_project(), a_worktree_is_found_through_its_commondir_file(), find_root(), normalize_root() (+5 more)

### Community 616 - "Crustly Persistent Memory v2: Technical Specification"
Cohesion: 0.11
Nodes (18): 16. Configuration, 17. Module layout, 19. Phases, 1. Summary, 20. Definition of done, 21. Decisions, 22. Rules for the implementing agent, 2. Current state (audited 2026-11-21) (+10 more)

### Community 617 - "estimate_memory_bytes.md"
Cohesion: 0.11
Nodes (13): Called by, Signature, Called by, Calls, Calls, Signature, Calls, Signature (+5 more)

### Community 618 - "SamplingDefaults/default/default.md"
Cohesion: 0.11
Nodes (13): Calls, Signature, Called by, Signature, Called by, Calls, Signature, Calls (+5 more)

### Community 619 - "LLMRequest/new.md"
Cohesion: 0.03
Nodes (60): Calls, Signature, Calls, Signature, Calls, Signature, Called by, Calls (+52 more)

### Community 620 - "Role"
Cohesion: 0.23
Nodes (11): Role, Assistant, System, User, StreamMessage, build_context(), compaction_fails_gracefully_with_insufficient_turns(), compaction_preserves_last_10_turns() (+3 more)

### Community 621 - "try_recall.md"
Cohesion: 0.14
Nodes (10): Called by, Signature, Called by, Signature, Called by, Calls, Signature, Called by (+2 more)

### Community 622 - "LoggingConfig/default/default.md"
Cohesion: 0.20
Nodes (7): Called by, Signature, Called by, Calls, Signature, Calls, Signature

### Community 624 - "render_block.md"
Cohesion: 0.11
Nodes (13): Calls, Signature, Calls, Signature, Calls, Signature, Calls, Signature (+5 more)

### Community 625 - "select.md"
Cohesion: 0.12
Nodes (13): Calls, Signature, Called by, Signature, Calls, Signature, Called by, Signature (+5 more)

### Community 626 - "scan.md"
Cohesion: 0.11
Nodes (13): Calls, Signature, Calls, Signature, Calls, Signature, Calls, Signature (+5 more)

### Community 627 - "render_llama_cpp_models.md"
Cohesion: 0.11
Nodes (13): Called by, Signature, Called by, Signature, Called by, Signature, Called by, Signature (+5 more)

### Community 628 - "ModelRouter/default/default.md"
Cohesion: 0.14
Nodes (10): Called by, Calls, Signature, Called by, Calls, Signature, Called by, Signature (+2 more)

### Community 629 - "agent/prefix.md"
Cohesion: 0.08
Nodes (22): Calls, Signature, Called by, Signature, Called by, Signature, Called by, Signature (+14 more)

### Community 630 - "AnthropicProvider/provider/complete.md"
Cohesion: 0.12
Nodes (13): Called by, Signature, Called by, Signature, Called by, Calls, Signature, Calls (+5 more)

### Community 631 - "drain_valid_utf8.md"
Cohesion: 0.11
Nodes (12): Called by, Calls, Signature, Calls, Signature, Calls, Signature, Calls (+4 more)

### Community 632 - "memory_minor_fixes_test.md"
Cohesion: 0.18
Nodes (8): Calls, Signature, Called by, Signature, Signature, Contains, Imports, Member of

### Community 633 - "memory_repository_test.rs"
Cohesion: 0.39
Nodes (15): candidates_hide_other_projects_and_inactive_memories(), deleted_memory_is_gone_from_storage_and_search(), find_by_hash_matches_only_the_same_scope(), fixed_now(), fts_search_finds_the_current_words_only(), fts_search_never_crosses_projects(), new_memory(), project() (+7 more)

### Community 634 - "GGUF Model Management Improvement Plan (informed by `llamastash`)"
Cohesion: 0.06
Nodes (31): 10. Relationship to existing docs, 1. What was analyzed, 2. Current state in Crustly, 3. Explicit non-goals (not porting these), 4. Gap analysis, 5. Proposed phases, 6. New dependencies, 7. Sequencing & effort summary (+23 more)

### Community 635 - "Strata Runtime Integration — Technical Specification v1.6"
Cohesion: 0.12
Nodes (16): 10. Capabilities (optional; P2), 13.1 Scenarios, 13.2 Notes, 13. Deployment and Network Topologies, 14. Hardware and Model Compatibility, 16. Acceptance Criteria and Traceability, 18. Architectural Decision Records, 19. Risks (+8 more)

### Community 636 - "LsTool/tool/execute.md"
Cohesion: 0.15
Nodes (10): Called by, Signature, Called by, Signature, Called by, Calls, Signature, Called by (+2 more)

### Community 637 - "list_local_models.md"
Cohesion: 0.12
Nodes (12): Called by, Signature, Called by, Calls, Calls, Signature, Calls, Signature (+4 more)

### Community 638 - "HttpTimeouts"
Cohesion: 0.08
Nodes (18): base_url_is_accepted_as_an_alias_of_endpoint(), default_connect_seconds(), default_headers_seconds(), default_idle_seconds(), model_label_defaults_to_the_instance_name(), OpenAICompatibleTimeouts, parse(), RESERVED_INSTANCE_NAMES (+10 more)

### Community 639 - "take.md"
Cohesion: 0.04
Nodes (41): Calls, Signature, Calls, Signature, Called by, Signature, Called by, Signature (+33 more)

### Community 640 - "ErrorCategory"
Cohesion: 0.14
Nodes (14): ErrorCategory, Authentication, Configuration, Connection, Context, HostNotAllowed, IncompleteResponse, Internal (+6 more)

### Community 641 - "render_processing_indicator.md"
Cohesion: 0.12
Nodes (12): Called by, Signature, Calls, Signature, Called by, Signature, Called by, Calls (+4 more)

### Community 642 - "ferris.rs"
Cohesion: 0.18
Nodes (14): every_frame_row_is_the_same_width(), ferris_blinks_and_waves(), FERRIS_ORANGE, ferris_walks_to_the_edge_and_back(), frame(), HEIGHT, lane_offset(), Mood (+6 more)

### Community 643 - "parse_nvidia_smi_csv.md"
Cohesion: 0.12
Nodes (11): Calls, Signature, Calls, Signature, Calls, Signature, Calls, Signature (+3 more)

### Community 644 - "parse_hf_shorthand.md"
Cohesion: 0.12
Nodes (11): Called by, Calls, Calls, Signature, Calls, Signature, Calls, Signature (+3 more)

### Community 645 - "quantization_hint_from_filename.md"
Cohesion: 0.12
Nodes (11): Called by, Calls, Signature, Calls, Signature, Calls, Signature, Calls (+3 more)

### Community 646 - "run_and_capture_stdout.md"
Cohesion: 0.20
Nodes (7): Calls, Signature, Calls, Signature, Called by, Calls, Signature

### Community 647 - "AgentConfig/default/default.md"
Cohesion: 0.29
Nodes (5): Called by, Calls, Signature, Called by, Signature

### Community 648 - "transcript.md"
Cohesion: 0.14
Nodes (11): Calls, Signature, Calls, Signature, Calls, Signature, Called by, Calls (+3 more)

### Community 649 - "semantic.md"
Cohesion: 0.06
Nodes (24): Signature, Signature, Signature, Signature, Calls, Signature, Called by, Calls (+16 more)

### Community 650 - "memory_store_test.rs"
Cohesion: 0.39
Nodes (15): a_model_cannot_replace_a_memory_the_user_saved(), a_secret_is_rejected_and_nothing_is_stored(), invalid_text_is_rejected_with_a_reason(), project(), recall_includes_own_project_and_global_only(), recall_is_none_when_nothing_is_stored(), recall_records_what_it_sent(), recent_work_is_added_only_on_the_first_request() (+7 more)

### Community 651 - "parse_skill_frontmatter_value.md"
Cohesion: 0.15
Nodes (9): Called by, Calls, Signature, Calls, Signature, Calls, Signature, Calls (+1 more)

### Community 652 - "extract_metadata_from_core_xml.md"
Cohesion: 0.20
Nodes (7): Called by, Calls, Signature, Calls, Calls, Signature, Signature

### Community 653 - "WebFetchTool/tool/execute.md"
Cohesion: 0.15
Nodes (9): Called by, Signature, Calls, Signature, Calls, Signature, Called by, Calls (+1 more)

### Community 654 - "assistant_message.md"
Cohesion: 0.13
Nodes (10): Calls, Signature, Called by, Signature, Calls, Signature, Calls, Signature (+2 more)

### Community 655 - "check_url_not_blocked.md"
Cohesion: 0.12
Nodes (12): Calls, Signature, Called by, Calls, Calls, Signature, Signature, Calls (+4 more)

### Community 656 - "memory_vectors_test.rs"
Cohesion: 0.40
Nodes (11): a_second_put_replaces_the_first_vector(), a_stored_vector_comes_back_for_its_model_only(), a_vector_whose_size_does_not_match_its_record_is_skipped(), forgetting_a_memory_removes_its_vector(), insert(), missing_lists_active_memories_without_a_vector_for_the_model(), now(), project() (+3 more)

### Community 657 - ".on_chunk"
Cohesion: 0.20
Nodes (16): a_code_block_after_text_streams_immediately(), a_reply_cut_off_before_the_done_chunk_is_an_error(), chunk(), json_after_text_is_streamed_as_text_and_never_run(), ollama_stream_error_is_reported(), OllamaStreamState, printed_tool_call_is_withheld_then_recovered(), read_file_tool() (+8 more)

### Community 658 - "memory_recall.md"
Cohesion: 0.16
Nodes (10): Calls, Signature, Called by, Calls, Signature, Called by, Signature, Contains (+2 more)

### Community 659 - "AnthropicProvider/new.md"
Cohesion: 0.12
Nodes (13): Called by, Calls, Signature, Called by, Signature, Calls, Signature, Calls (+5 more)

### Community 660 - "web_fetch.rs"
Cohesion: 0.12
Nodes (15): execute_denies_cloud_metadata_endpoint(), execute_denies_loopback_address(), html_to_text(), NEWLINE_RE, SCRIPT_RE, STYLE_RE, TAG_RE, test_html_to_text_decodes_entities() (+7 more)

### Community 661 - "📈 Status"
Cohesion: 0.13
Nodes (15): Next Priorities, Sprint 0-1 Achievements ✅ (Database & Foundation), Sprint 10: Multi-Provider Support + Quick Wins ✅, Sprint 11: Error Recovery & Resilience ✅, Sprint 12: Plan Mode Implementation ✅, Sprint 2 Achievements ✅ (Configuration System), Sprint 3 Achievements ✅ (Service Layer), Sprint 4 Achievements ✅ (LLM Integration) (+7 more)

### Community 662 - "ErrorCode"
Cohesion: 0.15
Nodes (13): ErrorCode, ConfigInvalid, ConfigMergeError, ConfigNotFound, PermissionDenied, PermissionNotGranted, ProviderAuthFailed, ProviderNotFound (+5 more)

### Community 663 - "configure_agent.md"
Cohesion: 0.03
Nodes (42): Calls, Signature, Called by, Calls, Signature, Called by, Signature, Called by (+34 more)

### Community 664 - "llama_cpp_model_lines"
Cohesion: 0.24
Nodes (13): format_param_count(), format_param_count_formats_at_the_expected_scale(), llama_cpp_model_fixture(), llama_cpp_model_lines(), llama_cpp_model_lines_labels_a_paired_and_an_unpaired_mmproj_entry_differently(), llama_cpp_model_lines_prefers_display_name_over_the_raw_filename(), llama_cpp_model_lines_shows_a_detail_line_only_when_selected(), llama_cpp_model_lines_shows_a_fit_tag_when_budget_is_known() (+5 more)

### Community 665 - "memory_test.rs"
Cohesion: 0.38
Nodes (12): fts_hits(), fts_index_follows_insert_update_and_delete(), global_facts_are_unique_across_the_global_scope(), global_memory_must_not_have_a_project(), insert_memory(), insert_project(), long_term_memory_tables_exist(), migrated_db() (+4 more)

### Community 666 - "Strata and other named OpenAI-compatible endpoints"
Cohesion: 0.15
Nodes (12): 1. Configure, 2. Check the connection, 3. Behaviour, 4. Topologies, 5. Troubleshooting, 6. Privacy, 7. Known limitations, 8. Rollback (+4 more)

### Community 667 - "PlanService/create.md"
Cohesion: 0.17
Nodes (9): Called by, Calls, Signature, Called by, Calls, Signature, Called by, Calls (+1 more)

### Community 668 - "read_gguf_metadata.md"
Cohesion: 0.07
Nodes (23): Called by, Signature, Calls, Signature, Calls, Signature, Calls, Signature (+15 more)

### Community 669 - "parse_rocm_smi_json.md"
Cohesion: 0.15
Nodes (9): Calls, Signature, Called by, Calls, Signature, Calls, Signature, Calls (+1 more)

### Community 670 - "detect_nvidia.md"
Cohesion: 0.15
Nodes (9): Calls, Signature, Called by, Calls, Signature, Called by, Calls, Signature (+1 more)

### Community 671 - "parse_vulkaninfo_summary.md"
Cohesion: 0.20
Nodes (7): Called by, Calls, Signature, Calls, Signature, Calls, Signature

### Community 672 - "parse_split_gguf_filename.md"
Cohesion: 0.15
Nodes (9): Called by, Calls, Calls, Signature, Calls, Signature, Calls, Signature (+1 more)

### Community 673 - "HardwareInfo/budget_bytes.md"
Cohesion: 0.17
Nodes (8): Calls, Signature, Calls, Signature, Calls, Signature, Called by, Signature

### Community 674 - "DenyToolRule/new.md"
Cohesion: 0.17
Nodes (8): Calls, Signature, Calls, Signature, Calls, Signature, Called by, Signature

### Community 675 - "DisplayMessage"
Cohesion: 0.19
Nodes (8): DisplayMessage, line_text(), message_header_timestamp_is_shown_in_local_time(), MessageLineCache, render_key(), render_message_lines(), render_perf_footer(), render_thinking_block()

### Community 676 - "TaskTool/tool/execute.md"
Cohesion: 0.17
Nodes (8): Called by, Signature, Called by, Signature, Calls, Signature, Called by, Signature

### Community 677 - "Cap/label.md"
Cohesion: 0.20
Nodes (7): Called by, Calls, Signature, Called by, Signature, Calls, Signature

### Community 678 - "trim_dxgi_description.md"
Cohesion: 0.22
Nodes (6): Called by, Calls, Signature, Signature, Calls, Signature

### Community 679 - "merge.md"
Cohesion: 0.22
Nodes (7): Called by, Calls, Signature, Called by, Signature, Calls, Signature

### Community 680 - "MCPClient"
Cohesion: 0.22
Nodes (3): MCPClient, send_request_errors_when_the_server_process_is_gone(), send_request_skips_a_notification_and_matches_the_response_for_its_own_id()

### Community 681 - "ErrorInfo/error.md"
Cohesion: 0.15
Nodes (9): Called by, Calls, Signature, Calls, Signature, Calls, Signature, Calls (+1 more)

### Community 682 - "2. Missing information"
Cohesion: 0.17
Nodes (11): 1.1 Wrong statements about the existing Crustly code, 1.2 Internal contradictions and wrong references, 1. Errors, 2.1 Configuration and selection, 2.2 Protocol behaviour, 2.3 Conversation state, 2.4 Diagnostics and process, 2. Missing information (+3 more)

### Community 683 - "doc_parser/test_tool_schema.md"
Cohesion: 0.22
Nodes (6): Called by, Signature, Called by, Signature, Calls, Signature

### Community 684 - "test_plan_state_transitions.md"
Cohesion: 0.17
Nodes (8): Calls, Signature, Called by, Signature, Called by, Signature, Called by, Signature

### Community 685 - "clip_has_audio_encoder_true_sets_is_audio_projector.md"
Cohesion: 0.15
Nodes (10): Calls, Signature, Calls, Signature, Calls, Signature, Called by, Signature (+2 more)

### Community 686 - "row_to_memory.md"
Cohesion: 0.18
Nodes (8): Called by, Calls, Signature, Called by, Calls, Signature, Called by, Signature

### Community 687 - "check_and_load_plan.md"
Cohesion: 0.18
Nodes (8): Called by, Signature, Called by, Calls, Signature, Called by, Calls, Signature

### Community 688 - "parameter_count_sums_across_tensor_dimensions.md"
Cohesion: 0.17
Nodes (8): Calls, Signature, Called by, Signature, Calls, Signature, Calls, Signature

### Community 689 - "hardware_detect.md"
Cohesion: 0.17
Nodes (7): Signature, Signature, Signature, Signature, Contains, Imports, Member of

### Community 690 - "gpu_vendor_from_pci_id.md"
Cohesion: 0.17
Nodes (8): Calls, Signature, Called by, Calls, Signature, Calls, Signature, Signature

### Community 691 - "vram_available_bytes.md"
Cohesion: 0.17
Nodes (8): Called by, Signature, Calls, Signature, Calls, Signature, Calls, Signature

### Community 692 - "PathBoundaryRule/check.md"
Cohesion: 0.20
Nodes (8): Called by, Signature, Called by, Calls, Signature, Called by, Calls, Signature

### Community 693 - "namespaced_tool_name.md"
Cohesion: 0.17
Nodes (8): Called by, Calls, Signature, Calls, Signature, Signature, Calls, Signature

### Community 694 - "provider/error.rs"
Cohesion: 0.20
Nodes (4): HOST_NOT_ALLOWED, RateLimitExceeded, Result, test_error_retryable()

### Community 695 - "location.md"
Cohesion: 0.08
Nodes (19): Called by, Calls, Signature, Called by, Calls, Signature, Called by, Calls (+11 more)

### Community 696 - "stop_reason_for"
Cohesion: 0.22
Nodes (7): collect_tool_calls(), stop_reason_for(), stream_without_tool_calls_ends_the_turn(), streamed_tool_calls_arrive_before_the_done_chunk(), to_ollama_format(), to_ollama_format_json_object_marker(), to_ollama_format_structured_schema()

### Community 697 - "steps"
Cohesion: 0.25
Nodes (11): steps, steps, GITHUB_TOKEN, steps, env, id, if, name (+3 more)

### Community 698 - "deduplicate_and_merge.md"
Cohesion: 0.10
Nodes (15): Called by, Calls, Signature, Called by, Signature, Called by, Calls, Signature (+7 more)

### Community 699 - "check_capabilities.md"
Cohesion: 0.11
Nodes (14): Called by, Calls, Signature, Calls, Signature, Called by, Calls, Signature (+6 more)

### Community 700 - "line.md"
Cohesion: 0.20
Nodes (8): Called by, Signature, Called by, Calls, Signature, Called by, Calls, Signature

### Community 701 - "find_syntax.md"
Cohesion: 0.18
Nodes (8): Called by, Calls, Signature, Called by, Calls, Signature, Calls, Signature

### Community 702 - "15. Testing Strategy"
Cohesion: 0.20
Nodes (10): 15.1 Principles, 15.2 Unit tests, 15.3 SSE tests, 15.4 Tool-call tests, 15.5 Mock server, 15.6 Real-Strata tests [V], 15.7 Agentic scenarios [Impl] (harness); results [V], 15.8 Regression tests (+2 more)

### Community 703 - "Top 5 improvements"
Cohesion: 0.20
Nodes (9): 1. Hybrid memory architecture, 2. Intelligent memory extraction, 3. Advanced hybrid retrieval and reranking, 4. Memory consolidation and forgetting, 5. Context-aware memory injection, My recommended architecture, One additional recommendation, Suggested implementation priority (+1 more)

### Community 704 - "23. Code knowledge from okf-rs (Phase 6, optional)"
Cohesion: 0.20
Nodes (10): 23.1 Does okf-rs help Crustly's memory?, 23.2 How Crustly talks to okf-rs, 23.3 Concept-anchored memories, 23.4 Drift detection, 23.5 Changes needed in okf-rs, 23.6 Sharing project decisions as OKF documents (later, explicit only), 23.7 Configuration, 23.8 Tests (+2 more)

### Community 705 - "24. Implementation tasks"
Cohesion: 0.20
Nodes (10): 24.1 How to run a task, 24.2 Phase 0: decisions and cleanup, 24.3 Phase 1: store, explicit memory, keyword recall, 24.4 Phase 2: semantic recall, 24.5 Phase 3: automatic extraction, 24.6 Phase 4: lifecycle and path-scoped memories, 24.7 Phase 5: hardening and documentation, 24.8 Phase 6: code knowledge from okf-rs (+2 more)

### Community 706 - "with"
Cohesion: 0.20
Nodes (10): with, asset_content_type, asset_name, asset_path, draft, prerelease, release_name, tag_name (+2 more)

### Community 707 - "build_sampler.md"
Cohesion: 0.20
Nodes (7): Called by, Calls, Calls, Signature, Signature, Calls, Signature

### Community 708 - "GpuVendor"
Cohesion: 0.25
Nodes (9): gpu_vendor_from_pci_id(), gpu_vendor_from_pci_id_falls_back_to_other_for_an_unrecognized_id(), gpu_vendor_from_pci_id_recognizes_the_three_named_vendors(), GpuVendor, Amd, Apple, Intel, Nvidia (+1 more)

### Community 709 - "tools/mod.rs"
Cohesion: 0.09
Nodes (19): distinct_paths_are_tracked_independently(), FileFingerprint, FileReadCache, fp(), matching_fingerprint_after_record_is_ok(), mismatched_fingerprint_is_stale(), never_read_path_is_rejected(), re_recording_updates_the_fingerprint() (+11 more)

### Community 710 - "map_ollama_error.md"
Cohesion: 0.20
Nodes (7): Called by, Calls, Signature, Calls, Signature, Calls, Signature

### Community 711 - "parse_size_string.md"
Cohesion: 0.20
Nodes (7): Called by, Calls, Calls, Signature, Calls, Signature, Signature

### Community 712 - "list_models.md"
Cohesion: 0.20
Nodes (7): Called by, Calls, Calls, Signature, Signature, Calls, Signature

### Community 713 - "available_space_at.md"
Cohesion: 0.20
Nodes (7): Calls, Signature, Called by, Calls, Signature, Calls, Signature

### Community 714 - "pull_model.md"
Cohesion: 0.20
Nodes (7): Called by, Calls, Calls, Signature, Signature, Calls, Signature

### Community 715 - "Deserialize"
Cohesion: 0.12
Nodes (8): all_tiers_resolve_to_non_empty_model(), ModelRouter, ModelTier, Balanced, Fast, Powerful, thinking_budget_by_tier(), token_limits_ordered_correctly()

### Community 716 - "nested_array_kv.md"
Cohesion: 0.20
Nodes (7): Calls, Signature, Called by, Calls, Signature, Calls, Signature

### Community 717 - "OpenAIProvider/provider/supported_models.md"
Cohesion: 0.20
Nodes (7): Called by, Signature, Called by, Calls, Signature, Calls, Signature

### Community 718 - "McpTool/new.md"
Cohesion: 0.20
Nodes (7): Calls, Signature, Called by, Calls, Signature, Called by, Signature

### Community 719 - "CodeKnowledge/resolve.md"
Cohesion: 0.11
Nodes (13): Called by, Calls, Signature, Called by, Calls, Signature, Called by, Calls (+5 more)

### Community 720 - "Review"
Cohesion: 0.20
Nodes (9): Optional: `--comment`, Optional: `--fix`, Review, Step 1: Determine the target, Step 2: Gather project guidelines, Step 3: Summarize the change, Step 4: Independent review passes, Step 5: Filter by confidence (+1 more)

### Community 721 - "11. Security and Privacy"
Cohesion: 0.22
Nodes (9): 11.1 Threat model, 11.2 Local deployments and locality [Impl] (M-05), 11.3 Remote deployments, 11.4 Endpoint validation, 11.5 No silent data movement (FR-14) [Decision] [Impl] (E-10, E-11), 11.6 Strata-specific protections, 11.7 Tool-call security, 11.8 Logging [Impl] (E-12) (+1 more)

### Community 722 - "release.yml"
Cohesion: 0.22
Nodes (8): env, CARGO_TERM_COLOR, UNIX_FEATURES, jobs, name, on, push, tags

### Community 723 - "MemoryLifecycleConfig/default/default.md"
Cohesion: 0.29
Nodes (5): Called by, Signature, Called by, Calls, Signature

### Community 724 - "SubAgentsConfig/default/default.md"
Cohesion: 0.29
Nodes (5): Called by, Signature, Called by, Calls, Signature

### Community 725 - "PlanTaskRepository/get_incomplete_tasks.md"
Cohesion: 0.29
Nodes (5): Called by, Calls, Signature, Calls, Signature

### Community 726 - "test_anthropic_provider_creation.md"
Cohesion: 0.22
Nodes (6): Called by, Signature, Called by, Signature, Calls, Signature

### Community 727 - "strip_html_tags.md"
Cohesion: 0.29
Nodes (5): Called by, Calls, Signature, Calls, Signature

### Community 728 - "a_string_array_between_two_kv_pairs_is_skipped_correctly.md"
Cohesion: 0.22
Nodes (6): Calls, Signature, Called by, Signature, Calls, Signature

### Community 729 - "parses_architecture_name_context_length_and_chat_template.md"
Cohesion: 0.22
Nodes (6): Calls, Signature, Calls, Signature, Called by, Signature

### Community 730 - "with_lock.md"
Cohesion: 0.20
Nodes (7): Called by, Signature, Called by, Signature, Called by, Calls, Signature

### Community 731 - "PlanExecMode"
Cohesion: 0.20
Nodes (7): PlanExecMode, AutoPlan, FullAuto, Interactive, PlanModeConfig, CLIPBOARD_TESTS, setting_auto_mode_state_shares_the_same_cell_as_a_clone()

### Community 732 - "McpToolDef"
Cohesion: 0.27
Nodes (3): McpToolDef, MCPClient, OkfServer

### Community 733 - "prune_keeps_only_the_current_model_and_counts_match.md"
Cohesion: 0.22
Nodes (6): Called by, Signature, Called by, Signature, Calls, Signature

### Community 734 - "detect_from_props.md"
Cohesion: 0.12
Nodes (12): Calls, Signature, Called by, Calls, Signature, Called by, Calls, Signature (+4 more)

### Community 735 - "rebind.md"
Cohesion: 0.20
Nodes (7): Calls, Signature, Called by, Calls, Signature, Called by, Signature

### Community 736 - "Capabilities/summary.md"
Cohesion: 0.29
Nodes (5): Called by, Calls, Signature, Calls, Signature

### Community 737 - "from_props.md"
Cohesion: 0.15
Nodes (9): Called by, Calls, Signature, Calls, Signature, Called by, Signature, Calls (+1 more)

### Community 738 - "detect_hardware.md"
Cohesion: 0.22
Nodes (6): Called by, Calls, Signature, Signature, Calls, Signature

### Community 739 - "ErrorInfo/new.md"
Cohesion: 0.22
Nodes (6): Calls, Signature, Calls, Signature, Called by, Signature

### Community 740 - "ErrorInfo/description.md"
Cohesion: 0.22
Nodes (6): Called by, Signature, Calls, Signature, Called by, Signature

### Community 741 - "3. Configuration"
Cohesion: 0.25
Nodes (8): 3.1 Objectives, 3.2 Provider instances (FR-03) [Decision] [Impl], 3.3 Configuration, 3.4 Endpoint handling [Impl], 3.5 Authentication [Decision] [Impl], 3.6 Timeouts [Impl], 3.7 Backward compatibility, 3. Configuration

### Community 742 - "6. Streaming Architecture"
Cohesion: 0.25
Nodes (8): 6.1 Responsibilities, 6.2 SSE parsing [Impl] (`provider/sse.rs`), 6.3 UTF-8, 6.4 Completion rule [Decision] [Impl] (M-06), 6.5 Lifecycle states, 6.6 Incomplete and cancelled replies (FR-12) [Decision] [Impl], 6.7 Stream errors, 6. Streaming Architecture

### Community 743 - "7. Tool Calling"
Cohesion: 0.25
Nodes (8): 7.1 Ownership, 7.2 Request mapping, 7.3 Response parsing [Impl] (M-11), 7.4 Printed tool calls and Strata's own recovery [Decision] [Impl] (E-07), 7.5 Malformed calls [Impl] (E-06), 7.6 Multiple calls (E-08), 7.7 Flow, 7. Tool Calling

### Community 744 - "PromptAnalyzer/new.md"
Cohesion: 0.15
Nodes (9): Called by, Signature, Calls, Signature, Called by, Calls, Signature, Calls (+1 more)

### Community 745 - "PlanRepository/delete.md"
Cohesion: 0.29
Nodes (5): Called by, Calls, Signature, Calls, Signature

### Community 746 - "redact_and_omit.md"
Cohesion: 0.25
Nodes (6): Called by, Calls, Signature, Called by, Calls, Signature

### Community 747 - "run_with_timeout.md"
Cohesion: 0.22
Nodes (6): Called by, Calls, Signature, Calls, Signature, Signature

### Community 748 - "ModelRecorder/provider/complete.md"
Cohesion: 0.33
Nodes (4): Calls, Signature, Called by, Signature

### Community 749 - "Spec"
Cohesion: 0.25
Nodes (7): Determine phase and target feature, Spec, Step 1: Specify, Step 2: Plan (`plan` argument), Step 3: Tasks (`tasks` argument), Step 4: Implement (`implement` argument), Step 5: Analyze (`analyze` argument)

### Community 750 - "1. Executive Summary"
Cohesion: 0.29
Nodes (7): 1.1 Objectives, 1.2 Design principles, 1.3 Requirements, 1.4 Scope, 1. Executive Summary, Functional, Non-functional

### Community 751 - "12. Automatic extraction (Phase 3)"
Cohesion: 0.29
Nodes (7): 12.1 When, 12.2 Input, 12.3 Prompt, 12.4 Validating the output, 12.5 Model and cost, 12.6 Failures, 12. Automatic extraction (Phase 3)

### Community 752 - "9. Recall"
Cohesion: 0.29
Nodes (7): 9.1 When, 9.2 Candidates, 9.3 Selection, 9.4 Ranking, 9.5 The recall block, 9.6 Budgets together, 9. Recall

### Community 753 - "build-release"
Cohesion: 0.29
Nodes (7): name, needs, permissions, runs-on, permissions, build-release, contents

### Community 754 - "include"
Cohesion: 0.29
Nodes (7): strategy, artifact_name, asset_name, os, target, include, matrix

### Community 755 - "PullProgress/fraction.md"
Cohesion: 0.22
Nodes (6): Calls, Calls, Signature, Signature, Called by, Signature

### Community 756 - "all_tiers_resolve_to_non_empty_model.md"
Cohesion: 0.22
Nodes (6): Calls, Signature, Called by, Signature, Calls, Signature

### Community 757 - "CrustlyError"
Cohesion: 0.22
Nodes (7): CrustlyError, Config, Database, Io, PermissionDenied, Provider, ToolExecution

### Community 758 - "try_create_azure.md"
Cohesion: 0.25
Nodes (6): Called by, Calls, Signature, Called by, Calls, Signature

### Community 759 - "complexity_stars.md"
Cohesion: 0.20
Nodes (7): Calls, Signature, Called by, Signature, Called by, Calls, Signature

### Community 760 - "resolve_skill_path.md"
Cohesion: 0.25
Nodes (6): Called by, Calls, Signature, Called by, Calls, Signature

### Community 761 - "resolve_skill.md"
Cohesion: 0.25
Nodes (6): Called by, Calls, Signature, Called by, Calls, Signature

### Community 762 - "send_request.md"
Cohesion: 0.12
Nodes (12): Called by, Calls, Signature, Called by, Calls, Signature, Calls, Signature (+4 more)

### Community 763 - "extract/check.md"
Cohesion: 0.29
Nodes (5): Called by, Calls, Signature, Calls, Signature

### Community 764 - "summary.md"
Cohesion: 0.29
Nodes (5): Called by, Calls, Signature, Called by, Signature

### Community 765 - "warning.md"
Cohesion: 0.29
Nodes (5): Called by, Calls, Signature, Calls, Signature

### Community 766 - "prompt_cache.rs"
Cohesion: 0.39
Nodes (6): a_changed_prompt_reuses_only_the_common_prefix(), a_growing_prompt_reuses_everything_already_cached(), prefill_batches(), prefill_is_split_into_batches_no_larger_than_n_batch(), reusable_prefix(), the_last_prompt_token_is_always_decoded_again()

### Community 767 - "17. Development Lifecycle and Implementation Plan"
Cohesion: 0.33
Nodes (6): 17.1 Phase overview and status, 17.2 Phase 0 — Discovery, 17.3 Phases 1–9, 17.4 Phase-to-acceptance traceability, 17.5 Remaining effort (indicative), 17. Development Lifecycle and Implementation Plan

### Community 768 - "4. Strata API Integration"
Cohesion: 0.33
Nodes (6): 4.1 Inference endpoint, 4.2 Request field policy [Decision] [Impl], 4.3 Model identifier, 4.4 Optional endpoints, 4.5 Health, 4. Strata API Integration

### Community 769 - "11. Embeddings (Phase 2)"
Cohesion: 0.33
Nodes (6): 11.1 Trait, 11.2 Providers, 11.3 Query and document prefixes, 11.4 Lifecycle, 11.5 Local resources, 11. Embeddings (Phase 2)

### Community 770 - "13. Lifecycle and path-scoped memories (Phase 4)"
Cohesion: 0.33
Nodes (6): 13.1 Near-duplicates, 13.2 Conflicts, 13.3 Consolidation, 13.4 Retention, 13.5 Path-scoped memories, 13. Lifecycle and path-scoped memories (Phase 4)

### Community 771 - "18. Testing"
Cohesion: 0.33
Nodes (6): 18.1 Unit tests, 18.2 Integration tests, 18.3 Acceptance tests, 18.4 Memory benchmark, 18.5 Performance, 18. Testing

### Community 772 - "tool_instructions_block.md"
Cohesion: 0.33
Nodes (4): Called by, Calls, Signature, Signature

### Community 773 - "with_strict.md"
Cohesion: 0.29
Nodes (5): Called by, Calls, Signature, Called by, Signature

### Community 774 - "skill_lookup_roots.md"
Cohesion: 0.29
Nodes (5): Called by, Signature, Called by, Calls, Signature

### Community 775 - "anthropic/test_supported_models.md"
Cohesion: 0.33
Nodes (4): Called by, Signature, Calls, Signature

### Community 776 - "acquire.md"
Cohesion: 0.29
Nodes (5): Called by, Calls, Signature, Calls, Signature

### Community 778 - "TaskStore/load.md"
Cohesion: 0.29
Nodes (5): Called by, Calls, Signature, Called by, Signature

### Community 779 - "should_extract.md"
Cohesion: 0.33
Nodes (4): Calls, Signature, Called by, Signature

### Community 780 - "cleanup_old_logs.md"
Cohesion: 0.29
Nodes (5): Called by, Calls, Signature, Calls, Signature

### Community 781 - "keyword_score.md"
Cohesion: 0.33
Nodes (4): Called by, Calls, Signature, Signature

### Community 782 - "passes_floor.md"
Cohesion: 0.33
Nodes (4): Called by, Signature, Calls, Signature

### Community 783 - "recency.md"
Cohesion: 0.33
Nodes (4): Called by, Calls, Signature, Signature

### Community 784 - "score.md"
Cohesion: 0.33
Nodes (4): Called by, Calls, Signature, Signature

### Community 785 - "test_error_info_with_retry.md"
Cohesion: 0.33
Nodes (4): Called by, Signature, Calls, Signature

### Community 786 - "color.md"
Cohesion: 0.33
Nodes (4): Called by, Signature, Calls, Signature

### Community 787 - "hints_skip_tools_that_are_not_available.md"
Cohesion: 0.33
Nodes (4): Calls, Signature, Called by, Signature

### Community 788 - "call_tool.md"
Cohesion: 0.29
Nodes (5): Called by, Calls, Signature, Calls, Signature

### Community 789 - "12. Observability"
Cohesion: 0.40
Nodes (5): 12.1 Baseline (required) [Impl], 12.2 Per-reply metrics [Impl] (parsing); field names [V], 12.3 Runtime metrics (optional; P2), 12.4 Connection diagnostic (FR-16) [Impl] (M-19), 12. Observability

### Community 790 - "5. Request Construction and Context"
Cohesion: 0.40
Nodes (5): 5.1 Mapping, 5.2 Prompt-prefix stability [Decision], 5.3 Context budget (FR-15) [Impl], 5.4 Reasoning [Impl] (FR-17; E-09), 5. Request Construction and Context

### Community 791 - "8. Error Handling"
Cohesion: 0.40
Nodes (5): 8.1 Categories [Impl] (`ErrorCategory`), 8.2 Status handling, 8.3 Retry policy (FR-11) [Decision] [Impl] (E-04), 8.4 User-facing messages, 8. Error Handling

### Community 792 - "9. Cancellation and Lifecycle"
Cohesion: 0.40
Nodes (5): 9.1 Requirements [Impl], 9.2 Runtime-side cancellation [V], 9.3 Concurrency, 9.4 Shutdown, 9. Cancellation and Lifecycle

### Community 793 - "14. Security and privacy"
Cohesion: 0.40
Nodes (5): 14.1 Secret scan, 14.2 Rendering, 14.3 Deletion that really deletes, 14.4 User control, 14. Security and privacy

### Community 794 - "create-release"
Cohesion: 0.40
Nodes (5): name, outputs, runs-on, create-release, upload_url

### Community 795 - "anthropic/test_context_window.md"
Cohesion: 0.33
Nodes (4): Called by, Signature, Calls, Signature

### Community 796 - "default_complexity.md"
Cohesion: 0.33
Nodes (4): Called by, Signature, Calls, Signature

### Community 797 - "2. Baseline: Existing Systems"
Cohesion: 0.50
Nodes (4): 2.1 Crustly (facts checked against the source), 2.2 Strata (relevant confirmed facts), 2.3 Compatibility baseline, 2. Baseline: Existing Systems

### Community 798 - "Appendix C — References"
Cohesion: 0.50
Nodes (4): Appendix C — References, Crustly, Evidence notes, Strata

### Community 799 - "10. Model-facing tools"
Cohesion: 0.50
Nodes (4): 10.1 `save_memory` (extended), 10.2 `search_memory`, 10.3 `forget_memory`, 10. Model-facing tools

### Community 800 - "6. Data model"
Cohesion: 0.50
Nodes (4): 6.1 Categories, 6.2 Schema, 6.3 Rust types, 6. Data model

### Community 801 - "publish-crate"
Cohesion: 0.50
Nodes (4): publish-crate, name, needs, runs-on

### Community 802 - "15. CLI and TUI"
Cohesion: 0.67
Nodes (3): 15.1 CLI, 15.2 TUI (Phase 1), 15. CLI and TUI

### Community 803 - "allow_all_never_confers_trust.md"
Cohesion: 0.33
Nodes (4): Calls, Signature, Called by, Signature

### Community 804 - "test_task_failure.md"
Cohesion: 0.33
Nodes (4): Calls, Signature, Called by, Signature

### Community 805 - "ToolCallParser"
Cohesion: 0.40
Nodes (4): ToolCallParser, Hermes, NativeQwen, OpenAI

### Community 807 - "Status"
Cohesion: 0.40
Nodes (5): Status, Idle, Off, Ready, Starting

### Community 808 - "lib.rs"
Cohesion: 0.50
Nodes (3): AUTHORS, DESCRIPTION, VERSION

## Knowledge Gaps
- **602 isolated node(s):** `Nvidia`, `Amd`, `Apple`, `Intel`, `Always` (+597 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 14751 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **205 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `Database` connect `Database` to `render.rs`, `app.rs`, `repository/plan.rs`, `error_scenarios_test.rs`, `MockProvider`, `db/mod.rs`, `App`, `PlanService`, `transfer.rs`, `SessionRepository`, `strata_agentic_test.rs`, `service.rs`, `memory/mod.rs`, `plan_crash_recovery_test.rs`, `identify`, `duration`, `plan_mode_integration_test.rs`, `semantic.rs`, `memory_extraction_test.rs`, `save_memory.rs`, `memory_code_knowledge_test.rs`, `memory_semantic_test.rs`, `runner.rs`, `forget_memory.rs`, `MessageRepository`, `search_memory.rs`, `Role`, `memory_repository_test.rs`, `memory_store_test.rs`, `memory_vectors_test.rs`, `memory_test.rs`?**
  _High betweenness centrality (0.026) - this node is a cross-community bridge._
- **Are the 10 inferred relationships involving `App` (e.g. with `LlamaCppProviderConfig` and `OllamaProviderConfig`) actually correct?**
  _`App` has 10 INFERRED edges - model-reasoned connections that need verification._
- **What connects `Nvidia`, `Amd`, `Apple` to the rest of the system?**
  _602 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `OpenAIStreamState/new.md` be split into smaller, more focused modules?**
  _Cohesion score 0.05017921146953405 - nodes in this community are weakly interconnected._
- **Why does `AgentService` connect `AgentService` to `factory.rs`, `render.rs`, `app.rs`, `cli/mod.rs`, `error_scenarios_test.rs`, `MockProvider`, `ToolResult`, `App`, `ToolResultCache`, `strata_agentic_test.rs`, `service.rs`, `ContextBudget`, `MemoryStore`, `registry.rs`, `ContentBlock`, `LLMRequest`, `prefix.rs`, `runner.rs`, `tools/mod.rs`, `Deserialize`?**
  _High betweenness centrality (0.015) - this node is a cross-community bridge._
- **Are the 25 inferred relationships involving `LLMRequest` (e.g. with `.complete()` and `.stream()`) actually correct?**
  _`LLMRequest` has 25 INFERRED edges - model-reasoned connections that need verification._
- **Should `OpenAIProvider/new.md` be split into smaller, more focused modules?**
  _Cohesion score 0.08307692307692308 - nodes in this community are weakly interconnected._