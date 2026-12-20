---
type: Rust Method
title: target
resource: tests/strata_real_test.rs#L108-L118
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/tests/strata_real_test/rs01_connection
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_real_test/rs02_discovery
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_real_test/rs07_authentication
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_real_test/rs08_host_check_per_topology
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_real_test/rs14_host_check_and_overflow_bodies
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn target(&self, key: Option<String>) -> DoctorTarget`

# Called by

- [rs01_connection](../../../../functions/tests/strata_real_test/rs01_connection.md)
- [rs02_discovery](../../../../functions/tests/strata_real_test/rs02_discovery.md)
- [rs07_authentication](../../../../functions/tests/strata_real_test/rs07_authentication.md)
- [rs08_host_check_per_topology](../../../../functions/tests/strata_real_test/rs08_host_check_per_topology.md)
- [rs14_host_check_and_overflow_bodies](../../../../functions/tests/strata_real_test/rs14_host_check_and_overflow_bodies.md)