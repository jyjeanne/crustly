---
type: Rust Function
title: allow_bash_trusts_only_the_listed_read_only_programs
resource: src/config/mod.rs#L2200-L2252
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/config/SecurityConfig/to_policy
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn allow_bash_trusts_only_the_listed_read_only_programs()`

# Calls

- [to_policy](../../../functions/src/config/SecurityConfig/to_policy.md)