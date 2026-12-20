---
type: Rust Module
title: openai_compatible
resource: src/config/openai_compatible.rs#L1-L268
generated:
  by: okf-rs/0.8.0
relationships:
  imports:
  - target: external/serde-deserialize-deserializer-serialize
    resolved_by: tree-sitter
    confidence: exact
  - target: external/super
    resolved_by: tree-sitter
    confidence: exact
  member_of:
  - target: packages/crustly
    resolved_by: tree-sitter
    confidence: exact
---

# Contains

- [OpenAICompatibleConfig](../../../classes/src/config/openai_compatible/OpenAICompatibleConfig.md)
- [OpenAICompatibleTimeouts](../../../classes/src/config/openai_compatible/OpenAICompatibleTimeouts.md)
- [default](../../../functions/src/config/openai_compatible/OpenAICompatibleTimeouts/default/default.md)
- [validate](../../../functions/src/config/openai_compatible/OpenAICompatibleConfig/validate.md)
- [model_label](../../../functions/src/config/openai_compatible/OpenAICompatibleConfig/model_label.md)
- [is_valid_instance_name](../../../functions/src/config/openai_compatible/is_valid_instance_name.md)
- [default_true](../../../functions/src/config/openai_compatible/default_true.md)
- [default_connect_seconds](../../../functions/src/config/openai_compatible/default_connect_seconds.md)
- [default_headers_seconds](../../../functions/src/config/openai_compatible/default_headers_seconds.md)
- [default_idle_seconds](../../../functions/src/config/openai_compatible/default_idle_seconds.md)
- [deserialize_optional_seconds](../../../functions/src/config/openai_compatible/deserialize_optional_seconds.md)
- [Seconds](../../../classes/src/config/openai_compatible/Seconds.md)
- [parse](../../../functions/src/config/openai_compatible/parse.md)
- [timeouts_default_and_accept_none](../../../functions/src/config/openai_compatible/timeouts_default_and_accept_none.md)
- [base_url_is_accepted_as_an_alias_of_endpoint](../../../functions/src/config/openai_compatible/base_url_is_accepted_as_an_alias_of_endpoint.md)
- [validation_rejects_bad_names_and_endpoints](../../../functions/src/config/openai_compatible/validation_rejects_bad_names_and_endpoints.md)
- [model_label_defaults_to_the_instance_name](../../../functions/src/config/openai_compatible/model_label_defaults_to_the_instance_name.md)

# Imports

- `serde::{Deserialize, Deserializer, Serialize}`
- `super::*`

# Member of

- [crustly](../../../packages/crustly.md)