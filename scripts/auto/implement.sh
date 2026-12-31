#!/usr/bin/env bash
# Implement one idea issue on a fresh branch in a worktree and open a PR
# that closes it. Needs an authenticated `gh`.
# Usage: implement.sh <issue-number> [--no-pr]
source "$(dirname "$0")/common.sh"
cd "$ROOT"
ISSUE="${1:?usage: implement.sh <issue-number> [--no-pr]}"
ISSUE="${ISSUE#\#}"
NO_PR="${2:-}"
# Only the owner's issues are built (CONTRIBUTING.md, "Suggesting an idea"):
# the issue text becomes the agent's instructions, and anyone can open one.
REPO="$(gh repo view --json nameWithOwner --jq .nameWithOwner)"
AUTHOR="$(gh api "repos/$REPO/issues/$ISSUE" --jq .user.login)" || { echo "no such issue: #$ISSUE" >&2; exit 2; }
if [[ "${AUTHOR,,}" != "$(tr '[:upper:]' '[:lower:]' <<<"${REPO%%/*}")" ]]; then
  echo "#$ISSUE was opened by $AUTHOR, not the repo's owner: write our own issue from it first" >&2; exit 2
fi
TITLE="$(gh issue view "$ISSUE" --json title --jq .title)" || { echo "no such issue: #$ISSUE" >&2; exit 2; }
IDEA_TEXT="$(gh issue view "$ISSUE" --json title,body --jq '"# \(.title)\n\n\(.body)"')"
# Branches are named after the feature: feat/<slug of the issue title>.
SLUG="$(tr '[:upper:]' '[:lower:]' <<<"$TITLE" | sed -E 's/[^a-z0-9]+/-/g; s/^-+|-+$//g' | cut -c1-40 | sed -E 's/-+$//')"
BRANCH="feat/$SLUG"
WT="$ROOT/.worktrees/$SLUG"
OUTCOME="/tmp/outcome-$ISSUE.md"

# Builds branch from and merge into the integration branch `next`; Paul
# merges next into main in batches (CONTRIBUTING.md, "Batching through next").
git fetch -q origin next main 2>/dev/null || true
BASE="$(git rev-parse --verify -q origin/next || git rev-parse --verify -q origin/main || git rev-parse main)"
git worktree add -q -b "$BRANCH" "$WT" "$BASE"
# The badge by an issue's title is GitHub's built-in Status, separate from the
# Stage field (ideas/README.md), so set both. Best effort, like the label.
progress() { # <Stage> <Status>
  local repo id
  repo="$(gh repo view --json nameWithOwner --jq .nameWithOwner)" || return 0
  gh api -X PATCH "repos/$repo/issues/$ISSUE" -f status="$2" >/dev/null || true
  id="$(gh api "repos/$repo/issues/$ISSUE/issue-field-values" \
    --jq '.[] | select(.issue_field_name == "Stage") | .issue_field_id' || true)"
  [[ -z "$id" ]] || printf '{"issue_field_values":[{"field_id":%s,"value":"%s"}]}' "$id" "$1" \
    | gh api -X POST "repos/$repo/issues/$ISSUE/issue-field-values" --input - >/dev/null || true
}
# Claim the issue so parallel runs skip it (see ideas/README.md).
progress "In progress" "In progress"
gh issue edit "$ISSUE" --add-label in-progress >/dev/null || true
gh issue comment "$ISSUE" --body "Working on this in \`$BRANCH\` (scripts/auto/implement.sh)." >/dev/null || true
cd "$WT"

cargo build --release -q -p polsim
./target/release/polsim balance --runs 2000 --json > /tmp/before-$SLUG.json || true

run_claude "Read,Edit,Write,Glob,Grep,Bash(cargo:*),Bash(./scripts/check.sh:*),Bash(./target/release/polsim:*),Bash(git mv:*),Bash(git status:*),Bash(git diff:*)" "$(cat <<PROMPT
Implement this idea (GitHub issue #$ISSUE) for the game in this repository.
Follow CLAUDE.md strictly (content over code, never loosen balance.toml,
fictional setting).

--- idea: issue #$ISSUE ---
$IDEA_TEXT
--- end idea ---

When done: write a short "## Outcome" section to $OUTCOME describing what
you changed and the before/after balance numbers; it goes into the PR body.
If players would notice the change, describe it in a new file
\`changes/${SLUG}.md\` (format: changes/README.md), ending every
bullet with (#$ISSUE); never edit CHANGELOG.md. Don't edit balance.toml or
docs/DECISION_TREE.md: both are updated at release, and PRs that touch them conflict with each other.
Iterate until ./scripts/check.sh passes. Do not commit.
PROMPT
)"

if ! ./scripts/check.sh; then
  echo "checks failed; leaving worktree for inspection: $WT" >&2
  gh issue edit "$ISSUE" --remove-label in-progress >/dev/null || true
  progress "Todo" "Backlog"
  exit 1
fi

# The "after" numbers double as this idea's entry in the balance history,
# recorded only after a green check (check.sh itself never writes it, so
# local runs don't dirty the tree). One file per idea, so parallel PRs never
# conflict on it. `commit` is the base the branch started from.
./target/release/polsim balance --runs 2000 --json \
  --history "reports/history/${SLUG}.jsonl" \
  --commit "$(git rev-parse --short=9 "$BASE")" --label "$SLUG" \
  --date "$(date -u +%F)" > /tmp/after-$SLUG.json
# Shared files are updated at release; keeping them out of the PR is what
# stops parallel PRs conflicting.
git checkout -q -- docs/DECISION_TREE.md CHANGELOG.md 2>/dev/null || true
git add -A
git commit -q -m "feat: ${TITLE}

Implemented by the automation loop from issue #${ISSUE}.

Co-Authored-By: Claude <noreply@anthropic.com>"

if [[ "$NO_PR" == "--no-pr" ]]; then
  echo "committed on $BRANCH in $WT (no PR)"; exit 0
fi
git push -q -u origin "$BRANCH"
summary() { python3 -c 'import json,sys; d=json.load(open(sys.argv[1])); print(" | ".join(f"{k}: win {v["win_rate"]:.0%}, dominant {len(v["dominant_options"])}" for k,v in d.items()))' "$1" 2>/dev/null || echo n/a; }
gh pr create --base next --head "$BRANCH" --title "feat: ${TITLE}" --body "$(cat <<BODY
Closes #${ISSUE}

Automated implementation of idea #${ISSUE}.

$(cat "$OUTCOME" 2>/dev/null || true)

**Balance before:** $(summary /tmp/before-$SLUG.json)
**Balance after:**  $(summary /tmp/after-$SLUG.json)

All gates in \`scripts/check.sh\` passed locally.

🤖 Generated with [Claude Code](https://claude.com/claude-code)
BODY
)"
progress "In review" "In review"
# Squash-merge into next by itself once CI is green. Never for PRs into main.
gh pr merge "$BRANCH" --auto --squash || echo "could not enable auto-merge; merge into next by hand" >&2
