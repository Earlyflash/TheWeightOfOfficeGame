#!/usr/bin/env bash
# Keep the batch merge ready for Paul (CONTRIBUTING.md, "Batching through next"):
#  1. If main has changes that next lacks (a release PR, or a PR that went
#     straight to main), open a "sync main into next" PR and let it
#     auto-merge with a merge commit.
#  2. If next has changes that main lacks, open or refresh the single
#     next -> main PR, listing every build PR it carries.
# Never merges into main. Uses only `gh api` (REST), so it also runs in cloud
# sessions. Usage: scripts/auto/promote-next.sh [--dry-run]
set -euo pipefail
DRY="${1:-}"
REPO="$(gh api 'repos/{owner}/{repo}' --jq .full_name)"
OWNER="${REPO%%/*}"
API="repos/$REPO"

open_pr() { # base head -> number of the open PR from head into base, or empty
  gh api "$API/pulls?state=open&base=$1&head=$OWNER:$2&per_page=1" --jq '.[0].number // empty'
}
auto_merge() { # number method; cloud sessions use the ccr route, laptops gh pr
  gh api -X PUT "$API/pulls/$1/ccr/auto_merge" -f merge_method="$2" >/dev/null 2>&1 \
    || gh pr merge "$1" -R "$REPO" --auto "--$2" >/dev/null 2>&1 \
    || echo "could not enable auto-merge on #$1; merge it by hand" >&2
}
changed_files() { # base head -> number of files whose content differs
  gh api "$API/compare/$1...$2" --jq '.files | length'
}

# 1. main -> next sync. The next ruleset requires PRs to be up to date with
#    next, which main itself never is, so the PR comes from a throwaway
#    branch that starts at main; update-behind-prs.yml merges next into it.
SYNC=admin/sync-main-into-next
if [[ "$(changed_files next main)" -gt 0 ]]; then
  n="$(open_pr next "$SYNC")"
  if [[ "$DRY" != --dry-run ]]; then
    main_sha="$(gh api "$API/git/ref/heads/main" --jq .object.sha)"
    if [[ -n "$n" ]]; then # bring in anything newer on main
      gh api -X POST "$API/merges" -f base="$SYNC" -f head=main --silent \
        || echo "could not merge main into $SYNC (conflict?); fix #$n by hand" >&2
    else
      gh api -X PATCH "$API/git/refs/heads/$SYNC" -f sha="$main_sha" -F force=true --silent 2>/dev/null \
        || gh api -X POST "$API/git/refs" -f ref="refs/heads/$SYNC" -f sha="$main_sha" --silent
      n="$(gh api -X POST "$API/pulls" -f base=next -f head="$SYNC" \
        -f title="admin: sync main into next" \
        -f body="Brings changes that went straight to \`main\` into \`next\`, so the next batch merge doesn't conflict. Merges itself with a merge commit once CI is green (scripts/auto/promote-next.sh)." \
        --jq .number)"
    fi
  fi
  echo "sync main -> next: #${n:-<would open>}"
  [[ -n "$n" && "$DRY" != --dry-run ]] && auto_merge "$n" merge
fi

# 2. next -> main batch PR.
files="$(changed_files main next)"
if [[ "$files" -eq 0 ]]; then
  echo "next has nothing main lacks; no batch PR needed"; exit 0
fi
shas="$(gh api "$API/compare/main...next" --jq '[.commits[].sha]')"
# Merged build PRs whose squash commit is on next but not yet on main.
list="$(gh api "$API/pulls?state=closed&base=next&sort=updated&direction=desc&per_page=100" \
  | jq -r --argjson s "$shas" '
      [ .[] | select(.merged_at != null and (.merge_commit_sha as $m | $s | index($m))) ]
      | sort_by(.number)
      | map("- #\(.number) \(.title)" + (
          ([.body // "" | scan("(?i)(?:close[sd]?|fix(?:e[sd])?|resolve[sd]?) +#([0-9]+)") | .[0]] | unique
           | if length > 0 then " (closes " + (map("#" + .) | join(", ")) + ")" else "" end)))
      | join("\n")')"
count="$(grep -c '^- ' <<<"$list" || true)"
body="$(cat <<BODY
Batch merge of \`next\` into \`main\`: $count build PR(s), $files file(s) changed.

**Merge with "Create a merge commit", not squash**, so \`next\` and \`main\` stay in step. Each build is already one squashed commit on \`next\`, so \`main\` keeps one commit per feature.

## What's in it

${list:-"- (direct pushes to next only)"}

Each PR above passed CI on Linux and Windows before it merged into \`next\`, and its idea issue closes when this PR merges. Review the combined diff, or open the PRs one by one. To drop one before merging, revert its commit on \`next\` with a PR into \`next\`.

## Checks

The gates on this PR run on the combined result, so they also catch PRs that pass on their own but clash together.

_Refreshed by scripts/auto/promote-next.sh._
BODY
)"
title="admin: merge next into main ($count change$([[ $count == 1 ]] || echo s))"
n="$(open_pr main next)"
if [[ "$DRY" == --dry-run ]]; then
  printf '%s\n\n%s\n' "$title" "$body"; exit 0
fi
if [[ -n "$n" ]]; then
  gh api -X PATCH "$API/pulls/$n" -f title="$title" -f body="$body" >/dev/null
  echo "refreshed batch PR #$n"
else
  n="$(gh api -X POST "$API/pulls" -f base=main -f head=next -f title="$title" -f body="$body" --jq .number)"
  echo "opened batch PR #$n"
fi
