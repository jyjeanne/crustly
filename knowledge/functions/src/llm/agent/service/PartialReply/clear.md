---
type: Rust Method
title: clear
resource: src/llm/agent/service.rs#L454-L458
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/llm/agent/service/run/AgentRun/call_model
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/tools/doc_parser/DocParserTool/parse_xml
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`pub(crate) fn clear(&self)`

# Called by

- [call_model](../../../../../../functions/src/llm/agent/service/run/AgentRun/call_model.md)
- [parse_xml](../../../../../../functions/src/llm/tools/doc_parser/DocParserTool/parse_xml.md)