---
type: Rust Method
title: provenance
resource: src/config/credentials.rs#L111-L116
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/config/credentials/ResolvedKey/describe
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/config/Config/resolve_provider_api_keys
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`pub fn provenance(&self) -> KeyProvenance`

# Called by

- [describe](../../../../../functions/src/config/credentials/ResolvedKey/describe.md)
- [resolve_provider_api_keys](../../../../../functions/src/config/Config/resolve_provider_api_keys.md)