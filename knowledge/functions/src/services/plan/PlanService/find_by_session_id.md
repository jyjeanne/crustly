---
type: Rust Method
title: find_by_session_id
resource: src/services/plan.rs#L51-L53
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/db/repository/plan/PlanRepository/find_by_session_id
    resolved_by: tree-sitter-receiver
    confidence: semantic
  called_by:
  - target: functions/src/services/plan/PlanService/get_most_recent_plan
    resolved_by: tree-sitter-receiver
    confidence: semantic
---

# Signature

`pub async fn find_by_session_id(&self, session_id: Uuid) -> Result<Vec<PlanDocument>>`

# Calls

- [find_by_session_id](../../../../../functions/src/db/repository/plan/PlanRepository/find_by_session_id.md)

# Called by

- [get_most_recent_plan](../../../../../functions/src/services/plan/PlanService/get_most_recent_plan.md)