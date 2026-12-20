---
type: Rust Module
title: factory
resource: src/llm/provider/factory.rs#L1-L1437
generated:
  by: okf-rs/0.8.0
relationships:
  imports:
  - target: external/super-anthropic-anthropicprovider-azure-azureopenaiprovider-error-providererror-gemini-geminiprovider-openai-openaiprovider-qwen-qwenprovider-toolcallparser-provider
    resolved_by: tree-sitter
    confidence: exact
  - target: external/crate-config-credentials-keysource
    resolved_by: tree-sitter
    confidence: exact
  - target: external/crate-config-config-openaicompatibleconfig-providerconfig-qwenproviderconfig
    resolved_by: tree-sitter
    confidence: exact
  - target: external/anyhow-context-result
    resolved_by: tree-sitter
    confidence: exact
  - target: external/async-trait-async-trait
    resolved_by: tree-sitter
    confidence: exact
  - target: external/std-sync-arc
    resolved_by: tree-sitter
    confidence: exact
  - target: external/super-ollama-modeloverrides-ollamaprovider
    resolved_by: tree-sitter
    confidence: exact
  - target: external/super-openai-compatible-as-oc
    resolved_by: tree-sitter
    confidence: exact
  - target: external/super-super-error-providererror-result-as-providerresult-r-trait-providerstream-types-contentblock-llmrequest-llmresponse-stopreason-tokenusage
    resolved_by: tree-sitter
    confidence: exact
  - target: external/super
    resolved_by: tree-sitter
    confidence: exact
  - target: external/crate-config-config-providerconfig-providerconfigs-qwenproviderconfig
    resolved_by: tree-sitter
    confidence: exact
  - target: external/keysource
    resolved_by: tree-sitter
    confidence: exact
  - target: external/std-sync-atomic-atomicusize-ordering
    resolved_by: tree-sitter
    confidence: exact
  member_of:
  - target: packages/crustly
    resolved_by: tree-sitter
    confidence: exact
---

# Contains

- [FailoverProvider](../../../../classes/src/llm/provider/factory/FailoverProvider.md)
- [new](../../../../functions/src/llm/provider/factory/FailoverProvider/new.md)
- [request_for](../../../../functions/src/llm/provider/factory/FailoverProvider/request_for.md)
- [is_failover_error](../../../../functions/src/llm/provider/factory/FailoverProvider/is_failover_error.md)
- [complete](../../../../functions/src/llm/provider/factory/FailoverProvider/provider/complete.md)
- [stream](../../../../functions/src/llm/provider/factory/FailoverProvider/provider/stream.md)
- [name](../../../../functions/src/llm/provider/factory/FailoverProvider/provider/name.md)
- [is_local](../../../../functions/src/llm/provider/factory/FailoverProvider/provider/is_local.md)
- [default_model](../../../../functions/src/llm/provider/factory/FailoverProvider/provider/default_model.md)
- [supported_models](../../../../functions/src/llm/provider/factory/FailoverProvider/provider/supported_models.md)
- [context_window](../../../../functions/src/llm/provider/factory/FailoverProvider/provider/context_window.md)
- [calculate_cost](../../../../functions/src/llm/provider/factory/FailoverProvider/provider/calculate_cost.md)
- [create_provider](../../../../functions/src/llm/provider/factory/create_provider.md)
- [create_named_provider](../../../../functions/src/llm/provider/factory/create_named_provider.md)
- [try_create_azure](../../../../functions/src/llm/provider/factory/try_create_azure.md)
- [try_create_gemini](../../../../functions/src/llm/provider/factory/try_create_gemini.md)
- [try_create_ollama](../../../../functions/src/llm/provider/factory/try_create_ollama.md)
- [ollama_provider_from_config](../../../../functions/src/llm/provider/factory/ollama_provider_from_config.md)
- [try_create_ollama](../../../../functions/src/llm/provider/factory/try_create_ollama-2.md)
- [try_create_llama_cpp](../../../../functions/src/llm/provider/factory/try_create_llama_cpp.md)
- [try_create_llama_cpp](../../../../functions/src/llm/provider/factory/try_create_llama_cpp-2.md)
- [try_create_qwen](../../../../functions/src/llm/provider/factory/try_create_qwen.md)
- [configure_qwen](../../../../functions/src/llm/provider/factory/configure_qwen.md)
- [try_create_openai](../../../../functions/src/llm/provider/factory/try_create_openai.md)
- [BaseUrlKey](../../../../classes/src/llm/provider/factory/BaseUrlKey.md)
- [key_for_base_url](../../../../functions/src/llm/provider/factory/key_for_base_url.md)
- [create_openai_compatible](../../../../functions/src/llm/provider/factory/create_openai_compatible.md)
- [configure_openai](../../../../functions/src/llm/provider/factory/configure_openai.md)
- [create_anthropic](../../../../functions/src/llm/provider/factory/create_anthropic.md)
- [a_cloud_key_is_not_sent_in_clear_text_to_another_machine](../../../../functions/src/llm/provider/factory/a_cloud_key_is_not_sent_in_clear_text_to_another_machine.md)
- [RateLimitedProvider](../../../../classes/src/llm/provider/factory/RateLimitedProvider.md)
- [complete](../../../../functions/src/llm/provider/factory/RateLimitedProvider/provider/complete.md)
- [stream](../../../../functions/src/llm/provider/factory/RateLimitedProvider/provider/stream.md)
- [name](../../../../functions/src/llm/provider/factory/RateLimitedProvider/provider/name.md)
- [default_model](../../../../functions/src/llm/provider/factory/RateLimitedProvider/provider/default_model.md)
- [supported_models](../../../../functions/src/llm/provider/factory/RateLimitedProvider/provider/supported_models.md)
- [context_window](../../../../functions/src/llm/provider/factory/RateLimitedProvider/provider/context_window.md)
- [calculate_cost](../../../../functions/src/llm/provider/factory/RateLimitedProvider/provider/calculate_cost.md)
- [SucceedingProvider](../../../../classes/src/llm/provider/factory/SucceedingProvider.md)
- [complete](../../../../functions/src/llm/provider/factory/SucceedingProvider/provider/complete.md)
- [stream](../../../../functions/src/llm/provider/factory/SucceedingProvider/provider/stream.md)
- [name](../../../../functions/src/llm/provider/factory/SucceedingProvider/provider/name.md)
- [default_model](../../../../functions/src/llm/provider/factory/SucceedingProvider/provider/default_model.md)
- [supported_models](../../../../functions/src/llm/provider/factory/SucceedingProvider/provider/supported_models.md)
- [context_window](../../../../functions/src/llm/provider/factory/SucceedingProvider/provider/context_window.md)
- [calculate_cost](../../../../functions/src/llm/provider/factory/SucceedingProvider/provider/calculate_cost.md)
- [test_failover_on_rate_limit_tries_next_provider](../../../../functions/src/llm/provider/factory/test_failover_on_rate_limit_tries_next_provider.md)
- [ModelRecorder](../../../../classes/src/llm/provider/factory/ModelRecorder.md)
- [complete](../../../../functions/src/llm/provider/factory/ModelRecorder/provider/complete.md)
- [stream](../../../../functions/src/llm/provider/factory/ModelRecorder/provider/stream.md)
- [name](../../../../functions/src/llm/provider/factory/ModelRecorder/provider/name.md)
- [default_model](../../../../functions/src/llm/provider/factory/ModelRecorder/provider/default_model.md)
- [supported_models](../../../../functions/src/llm/provider/factory/ModelRecorder/provider/supported_models.md)
- [context_window](../../../../functions/src/llm/provider/factory/ModelRecorder/provider/context_window.md)
- [calculate_cost](../../../../functions/src/llm/provider/factory/ModelRecorder/provider/calculate_cost.md)
- [test_failover_sends_the_secondary_its_own_model](../../../../functions/src/llm/provider/factory/test_failover_sends_the_secondary_its_own_model.md)
- [named_providers_must_be_known_and_configured](../../../../functions/src/llm/provider/factory/named_providers_must_be_known_and_configured.md)
- [test_failover_all_fail_returns_last_error](../../../../functions/src/llm/provider/factory/test_failover_all_fail_returns_last_error.md)
- [test_create_provider_with_anthropic](../../../../functions/src/llm/provider/factory/test_create_provider_with_anthropic.md)
- [test_create_provider_with_openai](../../../../functions/src/llm/provider/factory/test_create_provider_with_openai.md)
- [test_create_provider_with_azure](../../../../functions/src/llm/provider/factory/test_create_provider_with_azure.md)
- [test_disabled_azure_falls_through_to_anthropic](../../../../functions/src/llm/provider/factory/test_disabled_azure_falls_through_to_anthropic.md)
- [test_create_provider_with_gemini](../../../../functions/src/llm/provider/factory/test_create_provider_with_gemini.md)
- [test_create_provider_with_gemini_custom_base_url_and_model](../../../../functions/src/llm/provider/factory/test_create_provider_with_gemini_custom_base_url_and_model.md)
- [gemini_without_api_key_falls_through_to_anthropic](../../../../functions/src/llm/provider/factory/gemini_without_api_key_falls_through_to_anthropic.md)
- [disabled_gemini_is_skipped_in_favour_of_the_next_provider](../../../../functions/src/llm/provider/factory/disabled_gemini_is_skipped_in_favour_of_the_next_provider.md)
- [disabled_openai_is_skipped_in_favour_of_the_next_provider](../../../../functions/src/llm/provider/factory/disabled_openai_is_skipped_in_favour_of_the_next_provider.md)
- [disabled_qwen_is_skipped_in_favour_of_the_next_provider](../../../../functions/src/llm/provider/factory/disabled_qwen_is_skipped_in_favour_of_the_next_provider.md)
- [disabled_llama_cpp_is_skipped_in_favour_of_the_next_provider](../../../../functions/src/llm/provider/factory/disabled_llama_cpp_is_skipped_in_favour_of_the_next_provider.md)
- [absent_llama_cpp_config_does_not_affect_resolution](../../../../functions/src/llm/provider/factory/absent_llama_cpp_config_does_not_affect_resolution.md)
- [disabled_anthropic_fallback_fails_with_a_clear_message](../../../../functions/src/llm/provider/factory/disabled_anthropic_fallback_fails_with_a_clear_message.md)
- [test_create_provider_with_qwen](../../../../functions/src/llm/provider/factory/test_create_provider_with_qwen.md)
- [configure_qwen_auto_selects_openai_parser_for_coder_next](../../../../functions/src/llm/provider/factory/configure_qwen_auto_selects_openai_parser_for_coder_next.md)
- [configure_qwen_explicit_tool_parser_overrides_coder_next_auto_selection](../../../../functions/src/llm/provider/factory/configure_qwen_explicit_tool_parser_overrides_coder_next_auto_selection.md)
- [configure_qwen_keeps_hermes_default_for_other_models](../../../../functions/src/llm/provider/factory/configure_qwen_keeps_hermes_default_for_other_models.md)
- [test_create_provider_no_credentials](../../../../functions/src/llm/provider/factory/test_create_provider_no_credentials.md)

# Imports

- `super::{
    anthropic::AnthropicProvider,
    azure::AzureOpenAIProvider,
    error::ProviderError,
    gemini::GeminiProvider,
    openai::OpenAIProvider,
    qwen::{QwenProvider, ToolCallParser},
    Provider,
}`
- `crate::config::credentials::KeySource`
- `crate::config::{Config, OpenAICompatibleConfig, ProviderConfig, QwenProviderConfig}`
- `anyhow::{Context, Result}`
- `async_trait::async_trait`
- `std::sync::Arc`
- `super::ollama::{ModelOverrides, OllamaProvider}`
- `super::openai_compatible as oc`
- `super::super::{
        error::{ProviderError, Result as ProviderResult},
        r#trait::ProviderStream,
        types::{ContentBlock, LLMRequest, LLMResponse, StopReason, TokenUsage},
    }`
- `super::*`
- `crate::config::{Config, ProviderConfig, ProviderConfigs, QwenProviderConfig}`
- `KeySource::*`
- `std::sync::atomic::{AtomicUsize, Ordering}`

# Member of

- [crustly](../../../../packages/crustly.md)