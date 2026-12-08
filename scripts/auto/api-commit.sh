#!/usr/bin/env bash
# Commit the working tree's changes (edits, new files and deletions) to a
# branch through the GitHub GraphQL API instead of `git push`. GitHub signs a
# commit made this way, so it satisfies a "require signed commits" rule
# without a signing key. Used by .github/workflows/weekly-release.yml.
#   GH_TOKEN=... scripts/auto/api-commit.sh <branch> <headline> [body]
# Prints the new commit's SHA. The branch must be at the local HEAD: the API
# refuses the commit if it has moved on since, so nothing is overwritten.
set -euo pipefail
cd "$(dirname "$0")/../.."
BRANCH="${1:?usage: api-commit.sh <branch> <headline> [body]}"
HEADLINE="${2:?usage: api-commit.sh <branch> <headline> [body]}"
BODY="${3:-}"
REPO="${GITHUB_REPOSITORY:-$(gh repo view --json nameWithOwner --jq .nameWithOwner)}"

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
: > "$tmp/additions.jsonl"
: > "$tmp/deletions.jsonl"
# -z gives "status\0path\0" pairs with paths unquoted; --no-renames lists a
# rename as a deletion and an addition.
git add -A
while IFS= read -r -d '' status && IFS= read -r -d '' path; do
  case "$status" in
    D) jq -nc --arg p "$path" '{path: $p}' >> "$tmp/deletions.jsonl" ;;
    *) base64 -w0 < "$path" | jq -Rc --arg p "$path" '{path: $p, contents: .}' >> "$tmp/additions.jsonl" ;;
  esac
done < <(git diff --cached --no-renames --name-status -z)
git reset -q

if [[ ! -s "$tmp/additions.jsonl" && ! -s "$tmp/deletions.jsonl" ]]; then
  echo "error: nothing to commit" >&2; exit 1
fi

jq -n \
  --arg repo "$REPO" --arg branch "$BRANCH" --arg head "$(git rev-parse HEAD)" \
  --arg headline "$HEADLINE" --arg body "$BODY" \
  --slurpfile adds "$tmp/additions.jsonl" --slurpfile dels "$tmp/deletions.jsonl" '{
    query: "mutation($input: CreateCommitOnBranchInput!) { createCommitOnBranch(input: $input) { commit { oid } } }",
    variables: { input: {
      branch: { repositoryNameWithOwner: $repo, branchName: $branch },
      expectedHeadOid: $head,
      message: ({ headline: $headline } + (if $body == "" then {} else { body: $body } end)),
      fileChanges: { additions: $adds, deletions: $dels }
    } }
  }' > "$tmp/request.json"

gh api graphql --input "$tmp/request.json" --jq '.data.createCommitOnBranch.commit.oid'
