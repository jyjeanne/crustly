---
type: Rust Function
title: endpoint_is_loopback
resource: src/llm/provider/openai_compatible.rs#L163-L169
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/openai_compatible/host_of
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/llm/provider/factory/key_for_base_url
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/exposure_warnings
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_real_test/rs08_host_check_per_topology
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`pub fn endpoint_is_loopback(url: &Url) -> bool`

# Calls

- [host_of](../../../../../functions/src/llm/provider/openai_compatible/host_of.md)

# Called by

- [key_for_base_url](../../../../../functions/src/llm/provider/factory/key_for_base_url.md)
- [exposure_warnings](../../../../../functions/src/llm/provider/openai_compatible/exposure_warnings.md)
- [rs08_host_check_per_topology](../../../../../functions/tests/strata_real_test/rs08_host_check_per_topology.md)