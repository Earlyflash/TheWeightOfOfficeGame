#!/usr/bin/env bash
# Add GitHub "blocked by" relationships for every open Idea issue from its
# "Depends on: #a, #b" line (or the Idea form's "### Depends on" heading).
# Safe to re-run: existing links are skipped.
# Needs an authenticated `gh`. Usage: sync-dependencies.sh [--dry-run]
set -euo pipefail
repo="$(gh repo view --json nameWithOwner --jq .nameWithOwner)"
dry="${1:-}"
gh api --paginate "repos/$repo/issues?state=open&type=Idea&per_page=100" \
  --jq '.[] | select(.pull_request | not) | [.number, (.body // "")] | @json' |
while read -r row; do
  n="$(jq -r '.[0]' <<<"$row")"
  # "Depends on: #12" or the Idea form's "### Depends on" heading with the
  # issues on the next line; only a list of issues at the start counts
  # (same rule as next-idea.sh).
  deps="$(jq -r '.[1]' <<<"$row" |
    perl -0777 -ne 'print $1 if /^(?:#+[ \t]*)?depends on[ \t]*:?[ \t]*\n?(?:[ \t]*\n)*[ \t]*((?:#\d+[ \t,]*)+)/im' |
    grep -oE '#[0-9]+' | tr -d '#' || true)"
  [[ -n "$deps" ]] || continue
  have="$(gh api "repos/$repo/issues/$n/dependencies/blocked_by" --jq '.[].number' 2>/dev/null || true)"
  for dep in $deps; do
    grep -qx "$dep" <<<"$have" && continue
    id="$(gh api "repos/$repo/issues/$dep" --jq .id)"
    echo "#$n blocked by #$dep"
    [[ "$dry" == "--dry-run" ]] || gh api -X POST "repos/$repo/issues/$n/dependencies/blocked_by" -F issue_id="$id" >/dev/null
  done
done
