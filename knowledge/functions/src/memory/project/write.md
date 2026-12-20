---
type: Rust Function
title: write
resource: src/memory/project.rs#L130-L133
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/memory/project/a_linked_worktree_belongs_to_the_main_repository
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/memory/project/a_worktree_is_found_through_its_commondir_file
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/memory/project/a_submodule_under_a_worktrees_directory_is_its_own_project
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/memory/project/the_origin_url_is_read_for_display
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/memory/project/two_clones_of_one_remote_are_two_projects
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn write(path: &Path, text: &str)`

# Called by

- [a_linked_worktree_belongs_to_the_main_repository](../../../../functions/src/memory/project/a_linked_worktree_belongs_to_the_main_repository.md)
- [a_worktree_is_found_through_its_commondir_file](../../../../functions/src/memory/project/a_worktree_is_found_through_its_commondir_file.md)
- [a_submodule_under_a_worktrees_directory_is_its_own_project](../../../../functions/src/memory/project/a_submodule_under_a_worktrees_directory_is_its_own_project.md)
- [the_origin_url_is_read_for_display](../../../../functions/src/memory/project/the_origin_url_is_read_for_display.md)
- [two_clones_of_one_remote_are_two_projects](../../../../functions/src/memory/project/two_clones_of_one_remote_are_two_projects.md)