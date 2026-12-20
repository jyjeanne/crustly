---
type: Rust Module
title: strata_real_test
resource: tests/strata_real_test.rs#L1-L813
generated:
  by: okf-rs/0.8.0
relationships:
  imports:
  - target: external/crustly-llm-provider-openai-compatible-self-as-oc-authstate-doctortarget-hostcheck-httptimeouts-inferencestate-reachability
    resolved_by: tree-sitter
    confidence: exact
  - target: external/crustly-llm-provider-contentblock-contentdelta-errorcategory-llmrequest-message-openaiprovider-provider-streamevent-tool
    resolved_by: tree-sitter
    confidence: exact
  - target: external/futures-streamext
    resolved_by: tree-sitter
    confidence: exact
  - target: external/serde-json-json-value
    resolved_by: tree-sitter
    confidence: exact
  - target: external/std-io-write-as
    resolved_by: tree-sitter
    confidence: exact
  - target: external/std-time-duration-instant
    resolved_by: tree-sitter
    confidence: exact
  member_of:
  - target: packages/crustly
    resolved_by: tree-sitter
    confidence: exact
---

# Contains

- [Strata](../../classes/tests/strata_real_test/Strata.md)
- [strata](../../functions/tests/strata_real_test/strata.md)
- [timeouts](../../functions/tests/strata_real_test/timeouts.md)
- [provider_with_key](../../functions/tests/strata_real_test/Strata/provider_with_key.md)
- [provider](../../functions/tests/strata_real_test/Strata/provider.md)
- [target](../../functions/tests/strata_real_test/Strata/target.md)
- [request](../../functions/tests/strata_real_test/Strata/request.md)
- [raw](../../functions/tests/strata_real_test/Strata/raw.md)
- [record](../../functions/tests/strata_real_test/record.md)
- [Streamed](../../classes/tests/strata_real_test/Streamed.md)
- [stream_all](../../functions/tests/strata_real_test/stream_all.md)
- [text_of](../../functions/tests/strata_real_test/text_of.md)
- [read_tool](../../functions/tests/strata_real_test/read_tool.md)
- [millis](../../functions/tests/strata_real_test/millis.md)
- [rs01_connection](../../functions/tests/strata_real_test/rs01_connection.md)
- [rs02_discovery](../../functions/tests/strata_real_test/rs02_discovery.md)
- [rs03_inference](../../functions/tests/strata_real_test/rs03_inference.md)
- [rs04_tool_round_trip](../../functions/tests/strata_real_test/rs04_tool_round_trip.md)
- [rs05_cancellation_frees_the_slot](../../functions/tests/strata_real_test/rs05_cancellation_frees_the_slot.md)
- [rs06_runtime_restart](../../functions/tests/strata_real_test/rs06_runtime_restart.md)
- [rs07_authentication](../../functions/tests/strata_real_test/rs07_authentication.md)
- [rs08_host_check_per_topology](../../functions/tests/strata_real_test/rs08_host_check_per_topology.md)
- [rs09_first_token_latency](../../functions/tests/strata_real_test/rs09_first_token_latency.md)
- [rs10_done_and_eof](../../functions/tests/strata_real_test/rs10_done_and_eof.md)
- [rs11_keep_alive_format](../../functions/tests/strata_real_test/rs11_keep_alive_format.md)
- [rs12_timings_names](../../functions/tests/strata_real_test/rs12_timings_names.md)
- [rs13_tool_choice](../../functions/tests/strata_real_test/rs13_tool_choice.md)
- [rs14_host_check_and_overflow_bodies](../../functions/tests/strata_real_test/rs14_host_check_and_overflow_bodies.md)

# Imports

- `crustly::llm::provider::openai_compatible::{
    self as oc, AuthState, DoctorTarget, HostCheck, HttpTimeouts, InferenceState, Reachability,
}`
- `crustly::llm::provider::{
    ContentBlock, ContentDelta, ErrorCategory, LLMRequest, Message, OpenAIProvider, Provider,
    StreamEvent, Tool,
}`
- `futures::StreamExt`
- `serde_json::{json, Value}`
- `std::io::Write as _`
- `std::time::{Duration, Instant}`

# Member of

- [crustly](../../packages/crustly.md)