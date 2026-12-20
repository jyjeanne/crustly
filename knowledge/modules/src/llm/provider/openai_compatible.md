---
type: Rust Module
title: openai_compatible
resource: src/llm/provider/openai_compatible.rs#L1-L1343
generated:
  by: okf-rs/0.8.0
relationships:
  imports:
  - target: external/crate-config-openaicompatibleconfig-openaicompatibletimeouts
    resolved_by: tree-sitter
    confidence: exact
  - target: external/crate-llm-provider-capability-cap-capabilities
    resolved_by: tree-sitter
    confidence: exact
  - target: external/regex-regex
    resolved_by: tree-sitter
    confidence: exact
  - target: external/reqwest-url
    resolved_by: tree-sitter
    confidence: exact
  - target: external/serde-json-value
    resolved_by: tree-sitter
    confidence: exact
  - target: external/std-net-ipaddr
    resolved_by: tree-sitter
    confidence: exact
  - target: external/std-sync-atomic-atomicu32-ordering
    resolved_by: tree-sitter
    confidence: exact
  - target: external/std-sync-lazylock
    resolved_by: tree-sitter
    confidence: exact
  - target: external/std-time-duration
    resolved_by: tree-sitter
    confidence: exact
  - target: external/crate-config-credentials-self-keylookup-keyspec
    resolved_by: tree-sitter
    confidence: exact
  - target: external/pub-use-crate-config-credentials-keysource-resolvedkey
    resolved_by: tree-sitter
    confidence: exact
  - target: external/super
    resolved_by: tree-sitter
    confidence: exact
  - target: external/crate-config-credentials-tests-fakelookup
    resolved_by: tree-sitter
    confidence: exact
  member_of:
  - target: packages/crustly
    resolved_by: tree-sitter
    confidence: exact
---

# Contains

- [EndpointError](../../../../classes/src/llm/provider/openai_compatible/EndpointError.md)
- [normalize_chat_endpoint](../../../../functions/src/llm/provider/openai_compatible/normalize_chat_endpoint.md)
- [normalize_legacy_base_url](../../../../functions/src/llm/provider/openai_compatible/normalize_legacy_base_url.md)
- [collapse_slashes](../../../../functions/src/llm/provider/openai_compatible/collapse_slashes.md)
- [root_url](../../../../functions/src/llm/provider/openai_compatible/root_url.md)
- [models_url](../../../../functions/src/llm/provider/openai_compatible/models_url.md)
- [endpoint_is_local](../../../../functions/src/llm/provider/openai_compatible/endpoint_is_local.md)
- [endpoint_is_loopback](../../../../functions/src/llm/provider/openai_compatible/endpoint_is_loopback.md)
- [Host](../../../../classes/src/llm/provider/openai_compatible/Host.md)
- [host_of](../../../../functions/src/llm/provider/openai_compatible/host_of.md)
- [ip_is_local](../../../../functions/src/llm/provider/openai_compatible/ip_is_local.md)
- [exposure_warnings](../../../../functions/src/llm/provider/openai_compatible/exposure_warnings.md)
- [HttpTimeouts](../../../../classes/src/llm/provider/openai_compatible/HttpTimeouts.md)
- [default](../../../../functions/src/llm/provider/openai_compatible/HttpTimeouts/default/default.md)
- [from](../../../../functions/src/llm/provider/openai_compatible/HttpTimeouts/from-openaicompatibletimeouts/from.md)
- [default_api_key_env](../../../../functions/src/llm/provider/openai_compatible/default_api_key_env.md)
- [keyring_entry](../../../../functions/src/llm/provider/openai_compatible/keyring_entry.md)
- [key_spec](../../../../functions/src/llm/provider/openai_compatible/key_spec.md)
- [resolve_api_key](../../../../functions/src/llm/provider/openai_compatible/resolve_api_key.md)
- [resolve_api_key_from_system](../../../../functions/src/llm/provider/openai_compatible/resolve_api_key_from_system.md)
- [ReplyTimings](../../../../classes/src/llm/provider/openai_compatible/ReplyTimings.md)
- [timings_from_value](../../../../functions/src/llm/provider/openai_compatible/timings_from_value.md)
- [sanitize_server_message](../../../../functions/src/llm/provider/openai_compatible/sanitize_server_message.md)
- [error_message_from_body](../../../../functions/src/llm/provider/openai_compatible/error_message_from_body.md)
- [error_type_from_body](../../../../functions/src/llm/provider/openai_compatible/error_type_from_body.md)
- [is_host_check_rejection](../../../../functions/src/llm/provider/openai_compatible/is_host_check_rejection.md)
- [ContextWindow](../../../../classes/src/llm/provider/openai_compatible/ContextWindow.md)
- [new](../../../../functions/src/llm/provider/openai_compatible/ContextWindow/new.md)
- [record_discovered](../../../../functions/src/llm/provider/openai_compatible/ContextWindow/record_discovered.md)
- [discovered](../../../../functions/src/llm/provider/openai_compatible/ContextWindow/discovered.md)
- [configured](../../../../functions/src/llm/provider/openai_compatible/ContextWindow/configured.md)
- [effective](../../../../functions/src/llm/provider/openai_compatible/ContextWindow/effective.md)
- [context_from_props](../../../../functions/src/llm/provider/openai_compatible/context_from_props.md)
- [server_version_from_props](../../../../functions/src/llm/provider/openai_compatible/server_version_from_props.md)
- [LoadedModel](../../../../classes/src/llm/provider/openai_compatible/LoadedModel.md)
- [loaded_model_from_models](../../../../functions/src/llm/provider/openai_compatible/loaded_model_from_models.md)
- [as_positive_u32](../../../../functions/src/llm/provider/openai_compatible/as_positive_u32.md)
- [discover_context_window](../../../../functions/src/llm/provider/openai_compatible/discover_context_window.md)
- [get_json](../../../../functions/src/llm/provider/openai_compatible/get_json.md)
- [DoctorTarget](../../../../classes/src/llm/provider/openai_compatible/DoctorTarget.md)
- [Reachability](../../../../classes/src/llm/provider/openai_compatible/Reachability.md)
- [AuthState](../../../../classes/src/llm/provider/openai_compatible/AuthState.md)
- [HostCheck](../../../../classes/src/llm/provider/openai_compatible/HostCheck.md)
- [Health](../../../../classes/src/llm/provider/openai_compatible/Health.md)
- [InferenceState](../../../../classes/src/llm/provider/openai_compatible/InferenceState.md)
- [Diagnosis](../../../../classes/src/llm/provider/openai_compatible/Diagnosis.md)
- [to_json](../../../../functions/src/llm/provider/openai_compatible/Diagnosis/to_json.md)
- [is_ok](../../../../functions/src/llm/provider/openai_compatible/Diagnosis/is_ok.md)
- [fmt](../../../../functions/src/llm/provider/openai_compatible/Diagnosis/std-fmt-display/fmt.md)
- [diagnose](../../../../functions/src/llm/provider/openai_compatible/diagnose.md)
- [inference_probe](../../../../functions/src/llm/provider/openai_compatible/inference_probe.md)
- [describe_transport_error](../../../../functions/src/llm/provider/openai_compatible/describe_transport_error.md)
- [n](../../../../functions/src/llm/provider/openai_compatible/n.md)
- [endpoint_forms_resolve_to_one_url](../../../../functions/src/llm/provider/openai_compatible/endpoint_forms_resolve_to_one_url.md)
- [invalid_endpoints_are_refused](../../../../functions/src/llm/provider/openai_compatible/invalid_endpoints_are_refused.md)
- [legacy_base_url_is_fixed_only_in_the_v1_and_host_forms](../../../../functions/src/llm/provider/openai_compatible/legacy_base_url_is_fixed_only_in_the_v1_and_host_forms.md)
- [related_urls](../../../../functions/src/llm/provider/openai_compatible/related_urls.md)
- [locality](../../../../functions/src/llm/provider/openai_compatible/locality.md)
- [exposure_warnings_follow_the_endpoint_and_the_key](../../../../functions/src/llm/provider/openai_compatible/exposure_warnings_follow_the_endpoint_and_the_key.md)
- [cfg](../../../../functions/src/llm/provider/openai_compatible/cfg.md)
- [key_resolution_precedence](../../../../functions/src/llm/provider/openai_compatible/key_resolution_precedence.md)
- [server_messages_are_sanitized](../../../../functions/src/llm/provider/openai_compatible/server_messages_are_sanitized.md)
- [error_bodies_of_several_shapes](../../../../functions/src/llm/provider/openai_compatible/error_bodies_of_several_shapes.md)
- [context_window_resolution_and_clamping](../../../../functions/src/llm/provider/openai_compatible/context_window_resolution_and_clamping.md)
- [model_metadata_parsing](../../../../functions/src/llm/provider/openai_compatible/model_metadata_parsing.md)
- [timeouts_from_config](../../../../functions/src/llm/provider/openai_compatible/timeouts_from_config.md)
- [reply_timings_are_read_tolerantly](../../../../functions/src/llm/provider/openai_compatible/reply_timings_are_read_tolerantly.md)
- [server_version_is_read_from_props](../../../../functions/src/llm/provider/openai_compatible/server_version_is_read_from_props.md)

# Imports

- `crate::config::{OpenAICompatibleConfig, OpenAICompatibleTimeouts}`
- `crate::llm::provider::capability::{Cap, Capabilities}`
- `regex::Regex`
- `reqwest::Url`
- `serde_json::Value`
- `std::net::IpAddr`
- `std::sync::atomic::{AtomicU32, Ordering}`
- `std::sync::LazyLock`
- `std::time::Duration`
- `crate::config::credentials::{self, KeyLookup, KeySpec}`
- `pub use crate::config::credentials::{KeySource, ResolvedKey}`
- `super::*`
- `crate::config::credentials::tests::FakeLookup`

# Member of

- [crustly](../../../../packages/crustly.md)