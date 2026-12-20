---
type: Rust Module
title: config
resource: src/config/mod.rs#L1-L2685
generated:
  by: okf-rs/0.8.0
relationships:
  imports:
  - target: external/pub-use-crabrace-crabraceconfig-crabraceintegration
    resolved_by: tree-sitter
    confidence: exact
  - target: external/pub-use-credentials-keyprovenance-keysource
    resolved_by: tree-sitter
    confidence: exact
  - target: external/pub-use-openai-compatible-openaicompatibleconfig-openaicompatibletimeouts
    resolved_by: tree-sitter
    confidence: exact
  - target: external/pub-use-secrets-providersecrets-secretstring
    resolved_by: tree-sitter
    confidence: exact
  - target: external/pub-use-update-providerupdater-updateresult
    resolved_by: tree-sitter
    confidence: exact
  - target: external/anyhow-context-result
    resolved_by: tree-sitter
    confidence: exact
  - target: external/serde-deserialize-serialize
    resolved_by: tree-sitter
    confidence: exact
  - target: external/std-fs
    resolved_by: tree-sitter
    confidence: exact
  - target: external/std-path-path-pathbuf
    resolved_by: tree-sitter
    confidence: exact
  - target: external/crate-llm-tools-sandbox-allowall-andpolicy-bashcommandallowlist-denypathprefixrule-denytoolrule
    resolved_by: tree-sitter
    confidence: exact
  - target: external/super-super-credentials-tests-capture-logs-fakelookup
    resolved_by: tree-sitter
    confidence: exact
  - target: external/super-super-credentials-builtin-specs-keysource
    resolved_by: tree-sitter
    confidence: exact
  - target: external/super-super-config
    resolved_by: tree-sitter
    confidence: exact
  - target: external/super
    resolved_by: tree-sitter
    confidence: exact
  - target: external/tempfile-namedtempfile
    resolved_by: tree-sitter
    confidence: exact
  - target: external/crate-llm-tools-sandbox-policydecision
    resolved_by: tree-sitter
    confidence: exact
  member_of:
  - target: packages/crustly
    resolved_by: tree-sitter
    confidence: exact
---

# Contains

- [PlanExecMode](../../classes/src/config/PlanExecMode.md)
- [PlanModeConfig](../../classes/src/config/PlanModeConfig.md)
- [default_risk_threshold](../../functions/src/config/default_risk_threshold.md)
- [default_max_iterations](../../functions/src/config/default_max_iterations.md)
- [SecurityConfig](../../classes/src/config/SecurityConfig.md)
- [to_policy](../../functions/src/config/SecurityConfig/to_policy.md)
- [MemoryConfig](../../classes/src/config/MemoryConfig.md)
- [MemoryCodeKnowledgeConfig](../../classes/src/config/MemoryCodeKnowledgeConfig.md)
- [default](../../functions/src/config/MemoryCodeKnowledgeConfig/default/default.md)
- [default_code_knowledge_enabled](../../functions/src/config/default_code_knowledge_enabled.md)
- [default_code_knowledge_command](../../functions/src/config/default_code_knowledge_command.md)
- [default_code_knowledge_timeout_ms](../../functions/src/config/default_code_knowledge_timeout_ms.md)
- [MemoryEmbeddingsConfig](../../classes/src/config/MemoryEmbeddingsConfig.md)
- [default](../../functions/src/config/MemoryEmbeddingsConfig/default/default.md)
- [default_embed_provider](../../functions/src/config/default_embed_provider.md)
- [default_embed_model](../../functions/src/config/default_embed_model.md)
- [default_embed_base_url](../../functions/src/config/default_embed_base_url.md)
- [default_embed_query_timeout_ms](../../functions/src/config/default_embed_query_timeout_ms.md)
- [default_embed_batch_size](../../functions/src/config/default_embed_batch_size.md)
- [default_embed_min_similarity](../../functions/src/config/default_embed_min_similarity.md)
- [MemoryExtractionConfig](../../classes/src/config/MemoryExtractionConfig.md)
- [default](../../functions/src/config/MemoryExtractionConfig/default/default.md)
- [default_extraction_provider](../../functions/src/config/default_extraction_provider.md)
- [default_extraction_every](../../functions/src/config/default_extraction_every.md)
- [default_extraction_max](../../functions/src/config/default_extraction_max.md)
- [default_extraction_min_importance](../../functions/src/config/default_extraction_min_importance.md)
- [default](../../functions/src/config/MemoryConfig/default/default.md)
- [sanitized](../../functions/src/config/MemoryConfig/sanitized.md)
- [default_recall_max_tokens](../../functions/src/config/default_recall_max_tokens.md)
- [default_pinned_min_importance](../../functions/src/config/default_pinned_min_importance.md)
- [AgentConfig](../../classes/src/config/AgentConfig.md)
- [default](../../functions/src/config/AgentConfig/default/default.md)
- [default_max_tool_rounds](../../functions/src/config/default_max_tool_rounds.md)
- [max_wall_time](../../functions/src/config/AgentConfig/max_wall_time.md)
- [max_request_tokens](../../functions/src/config/AgentConfig/max_request_tokens.md)
- [SubAgentsConfig](../../classes/src/config/SubAgentsConfig.md)
- [default](../../functions/src/config/SubAgentsConfig/default/default.md)
- [default_max_concurrent_subagents](../../functions/src/config/default_max_concurrent_subagents.md)
- [AgentProfileConfig](../../classes/src/config/AgentProfileConfig.md)
- [RouterConfig](../../classes/src/config/RouterConfig.md)
- [FallbackConfig](../../classes/src/config/FallbackConfig.md)
- [default](../../functions/src/config/FallbackConfig/default/default.md)
- [VerificationConfig](../../classes/src/config/VerificationConfig.md)
- [default](../../functions/src/config/VerificationConfig/default/default.md)
- [default_episodic_budget](../../functions/src/config/default_episodic_budget.md)
- [default_compaction_threshold](../../functions/src/config/default_compaction_threshold.md)
- [default_true](../../functions/src/config/default_true.md)
- [McpServerConfig](../../classes/src/config/McpServerConfig.md)
- [McpExpose](../../classes/src/config/McpExpose.md)
- [ToolCacheConfig](../../classes/src/config/ToolCacheConfig.md)
- [default_read_file_ttl](../../functions/src/config/default_read_file_ttl.md)
- [default_glob_ttl](../../functions/src/config/default_glob_ttl.md)
- [default_grep_ttl](../../functions/src/config/default_grep_ttl.md)
- [default_web_search_ttl](../../functions/src/config/default_web_search_ttl.md)
- [default](../../functions/src/config/ToolCacheConfig/default/default.md)
- [ttl_secs_for](../../functions/src/config/ToolCacheConfig/ttl_secs_for.md)
- [ToolProfile](../../classes/src/config/ToolProfile.md)
- [ToolsConfig](../../classes/src/config/ToolsConfig.md)
- [McpConfig](../../classes/src/config/McpConfig.md)
- [Config](../../classes/src/config/Config.md)
- [DebugConfig](../../classes/src/config/DebugConfig.md)
- [ProviderConfigs](../../classes/src/config/ProviderConfigs.md)
- [builtin_section](../../functions/src/config/ProviderConfigs/builtin_section.md)
- [override_default_model](../../functions/src/config/ProviderConfigs/override_default_model.md)
- [override_builtin_default_model](../../functions/src/config/ProviderConfigs/override_builtin_default_model.md)
- [llama_cpp_models_dir](../../functions/src/config/ProviderConfigs/llama_cpp_models_dir.md)
- [llama_cpp_extra_model_paths](../../functions/src/config/ProviderConfigs/llama_cpp_extra_model_paths.md)
- [llama_cpp_ollama_models_dir](../../functions/src/config/ProviderConfigs/llama_cpp_ollama_models_dir.md)
- [ProviderConfig](../../classes/src/config/ProviderConfig.md)
- [enabled_empty](../../functions/src/config/ProviderConfig/enabled_empty.md)
- [QwenProviderConfig](../../classes/src/config/QwenProviderConfig.md)
- [default](../../functions/src/config/QwenProviderConfig/default/default.md)
- [OllamaProviderConfig](../../classes/src/config/OllamaProviderConfig.md)
- [OllamaModelConfig](../../classes/src/config/OllamaModelConfig.md)
- [ThinkSetting](../../classes/src/config/ThinkSetting.md)
- [as_str](../../functions/src/config/ThinkSetting/as_str.md)
- [LlamaCppProviderConfig](../../classes/src/config/LlamaCppProviderConfig.md)
- [default](../../functions/src/config/LlamaCppProviderConfig/default/default.md)
- [default_llama_cpp_n_ctx](../../functions/src/config/default_llama_cpp_n_ctx.md)
- [default](../../functions/src/config/OllamaProviderConfig/default/default.md)
- [default_ollama_host](../../functions/src/config/default_ollama_host.md)
- [default_enabled](../../functions/src/config/default_enabled.md)
- [DatabaseConfig](../../classes/src/config/DatabaseConfig.md)
- [default](../../functions/src/config/DatabaseConfig/default/default.md)
- [default_db_path](../../functions/src/config/default_db_path.md)
- [LoggingConfig](../../classes/src/config/LoggingConfig.md)
- [default](../../functions/src/config/LoggingConfig/default/default.md)
- [default_log_level](../../functions/src/config/default_log_level.md)
- [default](../../functions/src/config/Config/default/default.md)
- [merge_toml_tables](../../functions/src/config/merge_toml_tables.md)
- [load](../../functions/src/config/Config/load.md)
- [load_from_path](../../functions/src/config/Config/load_from_path.md)
- [system_config_path](../../functions/src/config/Config/system_config_path.md)
- [project_config_path](../../functions/src/config/Config/project_config_path.md)
- [local_config_path](../../functions/src/config/Config/local_config_path.md)
- [from_layers](../../functions/src/config/Config/from_layers.md)
- [apply_env_overrides](../../functions/src/config/Config/apply_env_overrides.md)
- [resolve_provider_api_keys](../../functions/src/config/Config/resolve_provider_api_keys.md)
- [load_provider_api_keys](../../functions/src/config/Config/load_provider_api_keys.md)
- [validate](../../functions/src/config/Config/validate.md)
- [save](../../functions/src/config/Config/save.md)
- [key](../../functions/src/config/key.md)
- [parse](../../functions/src/config/parse.md)
- [api_key](../../functions/src/config/api_key.md)
- [every_builtin_provider_follows_the_same_precedence](../../functions/src/config/every_builtin_provider_follows_the_same_precedence.md)
- [a_keyring_key_enables_a_provider_without_a_section](../../functions/src/config/a_keyring_key_enables_a_provider_without_a_section.md)
- [a_disabled_section_stays_disabled](../../functions/src/config/a_disabled_section_stays_disabled.md)
- [missing_and_blank_keys](../../functions/src/config/missing_and_blank_keys.md)
- [keys_never_reach_logs_or_provenance](../../functions/src/config/keys_never_reach_logs_or_provenance.md)
- [model_override_targets_the_selected_provider](../../functions/src/config/model_override_targets_the_selected_provider.md)
- [model_override_respects_provider_precedence](../../functions/src/config/model_override_respects_provider_precedence.md)
- [model_override_reports_when_no_provider_can_take_it](../../functions/src/config/model_override_reports_when_no_provider_can_take_it.md)
- [model_override_skips_disabled_providers](../../functions/src/config/model_override_skips_disabled_providers.md)
- [model_override_targets_gemini_when_it_is_the_selected_provider](../../functions/src/config/model_override_targets_gemini_when_it_is_the_selected_provider.md)
- [model_override_skips_gemini_without_api_key](../../functions/src/config/model_override_skips_gemini_without_api_key.md)
- [allow_bash_trusts_only_the_listed_read_only_programs](../../functions/src/config/allow_bash_trusts_only_the_listed_read_only_programs.md)
- [empty_security_config_trusts_nothing](../../functions/src/config/empty_security_config_trusts_nothing.md)
- [test_default_config](../../functions/src/config/test_default_config.md)
- [test_config_validation](../../functions/src/config/test_config_validation.md)
- [an_mcp_server_can_limit_when_its_tools_are_offered](../../functions/src/config/an_mcp_server_can_limit_when_its_tools_are_offered.md)
- [test_config_validation_invalid_log_level](../../functions/src/config/test_config_validation_invalid_log_level.md)
- [test_config_validation_empty_crabrace_url](../../functions/src/config/test_config_validation_empty_crabrace_url.md)
- [test_config_from_toml](../../functions/src/config/test_config_from_toml.md)
- [test_config_save_and_load](../../functions/src/config/test_config_save_and_load.md)
- [config_file](../../functions/src/config/config_file.md)
- [layers](../../functions/src/config/layers.md)
- [test_from_layers_keeps_keys_the_later_file_does_not_set](../../functions/src/config/test_from_layers_keeps_keys_the_later_file_does_not_set.md)
- [test_from_layers_later_file_wins_on_the_same_key](../../functions/src/config/test_from_layers_later_file_wins_on_the_same_key.md)
- [test_from_layers_merges_nested_tables](../../functions/src/config/test_from_layers_merges_nested_tables.md)
- [test_from_layers_replaces_arrays_instead_of_concatenating](../../functions/src/config/test_from_layers_replaces_arrays_instead_of_concatenating.md)
- [test_from_layers_without_files_is_default](../../functions/src/config/test_from_layers_without_files_is_default.md)
- [test_from_layers_reports_the_files_on_an_invalid_value](../../functions/src/config/test_from_layers_reports_the_files_on_an_invalid_value.md)
- [test_from_layers_reports_the_file_with_a_syntax_error](../../functions/src/config/test_from_layers_reports_the_file_with_a_syntax_error.md)
- [test_config_env_overrides](../../functions/src/config/test_config_env_overrides.md)
- [test_provider_config_api_keys_from_env](../../functions/src/config/test_provider_config_api_keys_from_env.md)
- [test_ollama_config_from_env](../../functions/src/config/test_ollama_config_from_env.md)
- [test_ollama_provider_config_default](../../functions/src/config/test_ollama_provider_config_default.md)
- [test_system_config_path](../../functions/src/config/test_system_config_path.md)
- [test_local_config_path](../../functions/src/config/test_local_config_path.md)
- [test_debug_config_default](../../functions/src/config/test_debug_config_default.md)
- [test_provider_configs_default](../../functions/src/config/test_provider_configs_default.md)
- [test_database_config_default](../../functions/src/config/test_database_config_default.md)
- [test_logging_config_default](../../functions/src/config/test_logging_config_default.md)
- [memory_keys_default_when_absent](../../functions/src/config/memory_keys_default_when_absent.md)
- [memory_sanitized_restores_defaults_for_out_of_range_values](../../functions/src/config/memory_sanitized_restores_defaults_for_out_of_range_values.md)
- [memory_sanitized_keeps_valid_values](../../functions/src/config/memory_sanitized_keeps_valid_values.md)
- [MemoryLifecycleConfig](../../classes/src/config/MemoryLifecycleConfig.md)
- [default](../../functions/src/config/MemoryLifecycleConfig/default/default.md)
- [default_episode_retention_days](../../functions/src/config/default_episode_retention_days.md)

# Imports

- `pub use crabrace::{CrabraceConfig, CrabraceIntegration}`
- `pub use credentials::{KeyProvenance, KeySource}`
- `pub use openai_compatible::{OpenAICompatibleConfig, OpenAICompatibleTimeouts}`
- `pub use secrets::{ProviderSecrets, SecretString}`
- `pub use update::{ProviderUpdater, UpdateResult}`
- `anyhow::{Context, Result}`
- `serde::{Deserialize, Serialize}`
- `std::fs`
- `std::path::{Path, PathBuf}`
- `crate::llm::tools::sandbox::{
            AllowAll, AndPolicy, BashCommandAllowlist, DenyPathPrefixRule, DenyToolRule,
        }`
- `super::super::credentials::tests::{capture_logs, FakeLookup}`
- `super::super::credentials::{builtin_specs, KeySource}`
- `super::super::Config`
- `super::*`
- `tempfile::NamedTempFile`
- `crate::llm::tools::sandbox::PolicyDecision`

# Member of

- [crustly](../../packages/crustly.md)