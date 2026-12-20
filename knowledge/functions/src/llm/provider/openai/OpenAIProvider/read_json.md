---
type: Rust Method
title: read_json
resource: src/llm/provider/openai.rs#L775-L789
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/llm/provider/openai/OpenAIProvider/provider/complete
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`async fn read_json<T: serde::de::DeserializeOwned>( &self, response: reqwest::Response, ) -> Result<T>`

# Called by

- [complete](../../../../../../functions/src/llm/provider/openai/OpenAIProvider/provider/complete.md)