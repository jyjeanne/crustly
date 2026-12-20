---
type: Rust Method
title: validate
resource: src/config/mod.rs#L1820-L1854
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/memory/code_knowledge/CodeKnowledge/exists
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/memory/vector_index/VectorIndex/contains
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/config/test_config_validation
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/config/test_config_validation_invalid_log_level
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/config/test_config_validation_empty_crabrace_url
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/tests/openai_compatible_test/ac03_instance_does_not_displace_cloud_openai
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/tests/openai_compatible_test/invalid_instance_configuration_is_refused
    resolved_by: tree-sitter-receiver
    confidence: semantic
---

# Signature

`pub fn validate(&self) -> Result<()>`

# Calls

- [exists](../../../../functions/src/memory/code_knowledge/CodeKnowledge/exists.md)
- [contains](../../../../functions/src/memory/vector_index/VectorIndex/contains.md)

# Called by

- [test_config_validation](../../../../functions/src/config/test_config_validation.md)
- [test_config_validation_invalid_log_level](../../../../functions/src/config/test_config_validation_invalid_log_level.md)
- [test_config_validation_empty_crabrace_url](../../../../functions/src/config/test_config_validation_empty_crabrace_url.md)
- [ac03_instance_does_not_displace_cloud_openai](../../../../functions/tests/openai_compatible_test/ac03_instance_does_not_displace_cloud_openai.md)
- [invalid_instance_configuration_is_refused](../../../../functions/tests/openai_compatible_test/invalid_instance_configuration_is_refused.md)