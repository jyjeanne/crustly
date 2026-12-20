---
type: Rust Function
title: list_skills_discovers_project_local_skills_with_frontmatter
resource: src/llm/tools/skill.rs#L455-L472
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/tools/skill/list_skills
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/memory/MemoryStore/find
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn list_skills_discovers_project_local_skills_with_frontmatter()`

# Calls

- [list_skills](../../../../../functions/src/llm/tools/skill/list_skills.md)
- [find](../../../../../functions/src/memory/MemoryStore/find.md)