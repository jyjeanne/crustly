#!/usr/bin/env bash
# Print the ids of the draft releases that have this tag, one per line. Fails
# if a public release has it, or if GitHub does not answer: "I could not look"
# must never count as "there is none".
#
# Usage: GITHUB_REPOSITORY=<owner/repo> scripts/release/drafts.sh <tag>
set -euo pipefail

tag=${1:?usage: $0 <tag>}
# Not `gh release view`, which fails the same way for "not found" and an error.
# The list has the drafts, for a token that can write.
releases=$(gh api --paginate "repos/$GITHUB_REPOSITORY/releases?per_page=100" \
  --jq '.[] | "\(.draft) \(.id) \(.tag_name)"')

drafts=()
while read -r draft id name; do
  [ "$name" = "$tag" ] || continue
  if [ "$draft" != true ]; then
    echo "::error::$tag is already public" >&2
    exit 1
  fi
  drafts+=("$id")
done <<<"$releases"
[ "${#drafts[@]}" -eq 0 ] || printf '%s\n' "${drafts[@]}"
