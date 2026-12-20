---
type: Rust Function
title: extract_pdf_text
resource: src/llm/pdf_context.rs#L55-L60
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/tests/strata_agentic_test/Workspace/read
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/llm/pdf_context/augment_message_with_pdf
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`pub fn extract_pdf_text(path: &Path) -> Result<String, String>`

# Calls

- [read](../../../../functions/tests/strata_agentic_test/Workspace/read.md)

# Called by

- [augment_message_with_pdf](../../../../functions/src/llm/pdf_context/augment_message_with_pdf.md)