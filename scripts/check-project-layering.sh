#!/usr/bin/env bash
# src/project/ must not depend on the LLM providers (ADR 0009): analysing a
# repository makes no model call. Fails when it does.
#
# Usage: scripts/check-project-layering.sh

set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/.."

if grep -rnE '^[^/]*(llm::(\{[^}]*)?provider|project_annotator)' --include='*.rs' src/project; then
  echo "[layering] src/project must not use crate::llm::provider (see above)" >&2
  exit 1
fi
echo "[layering] ok"
