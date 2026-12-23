#!/usr/bin/env bash
# src/project/ (ADR 0009) and src/git/ (ADR 0012) must not depend on the LLM
# providers: neither makes a model call. src/verification/ must not use the
# LLM, TUI or database layers (ADR 0011). Fails when one does.
#
# Usage: scripts/check-project-layering.sh

set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/.."

if grep -rnE '^[^/]*(llm::(\{[^}]*)?provider|project_annotator)' --include='*.rs' src/project src/git; then
  echo "[layering] src/project and src/git must not use crate::llm::provider (see above)" >&2
  exit 1
fi
if grep -rnE '^[^/]*crate::(\{[^}]*)?\b(llm|tui|db)\b' --include='*.rs' src/verification; then
  echo "[layering] src/verification must not use crate::llm, crate::tui or crate::db (see above)" >&2
  exit 1
fi
echo "[layering] ok"
