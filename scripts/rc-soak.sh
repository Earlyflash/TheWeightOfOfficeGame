#!/usr/bin/env bash
# Release-candidate soak (#283): which commits to soak, and whether the one
# being released has soaked. .github/workflows/rc-soak.yml does the soaking.
#
#   scripts/rc-soak.sh candidates
#       Prints the commits to soak as JSON, [{"branch":..,"sha":..}]: always
#       next, and main too while it holds game changes that are neither
#       released nor what next has now (a batch PR waiting for its release).
#   scripts/rc-soak.sh check [commit]
#       Exit 0 if a soak that started in the last SOAK_HOURS (default 24)
#       passed on Linux and Windows with the same game files as commit
#       (default HEAD); 1 if none did; 2 if GitHub couldn't be asked.
#       Needs `gh`, signed in (GH_TOKEN in a workflow).
#
# A scheduled run's own commit is main's, whatever it checked out, so each
# passing machine uploads a marker artifact naming the commit
# it soaked: rc-soak-pass-<linux|windows>-<sha>.
set -euo pipefail
cd "$(dirname "$0")/.."

# What decides how the game plays: two commits with the same files here are
# the same build, even if docs, changelog or CI differ.
game_files=(crates content Cargo.toml Cargo.lock)
same_game() { git diff --quiet "$1" "$2" -- "${game_files[@]}"; }

candidates() {
  local main next latest
  next="$(git rev-parse origin/next)"
  main="$(git rev-parse origin/main)"
  latest="$(git tag --list 'v[0-9]*' --sort=-v:refname | grep -E '^v[0-9]+\.[0-9]+\.[0-9]+$' | head -n1 || true)"
  printf '[{"branch":"next","sha":"%s"}' "$next"
  if ! same_game "$main" "$next" && { [[ -z "$latest" ]] || ! same_game "$main" "$latest"; }; then
    printf ',{"branch":"main","sha":"%s"}' "$main"
  fi
  printf ']\n'
}

check() {
  local commit hours since repo runs run names sha
  commit="$(git rev-parse --verify "${1:-HEAD}^{commit}")"
  hours="${SOAK_HOURS:-24}"
  since="$(date -u -d "$hours hours ago" +%Y-%m-%dT%H:%M:%SZ)"
  repo="${GITHUB_REPOSITORY:-Earlyflash/TheWeightOfOfficeGame}"
  # Runs on pull requests soak unmerged work, so they never count. A run may
  # be red for one candidate and green for the other: the markers decide.
  runs="$(gh api "repos/$repo/actions/workflows/rc-soak.yml/runs?per_page=50&created=%3E%3D$since" \
    --jq '.workflow_runs[] | select(.event != "pull_request") | .id')" || return 2
  for run in $runs; do
    names="$(gh api "repos/$repo/actions/runs/$run/artifacts?per_page=100" --jq '.artifacts[].name')" || return 2
    for sha in $(sed -n 's/^rc-soak-pass-linux-\([0-9a-f]\{40\}\)$/\1/p' <<< "$names"); do
      grep -qx "rc-soak-pass-windows-$sha" <<< "$names" || continue
      git cat-file -e "$sha^{commit}" 2> /dev/null || git fetch --quiet origin "$sha" || continue
      if same_game "$sha" "$commit"; then
        echo "${commit:0:9} soaked green as ${sha:0:9}: https://github.com/$repo/actions/runs/$run"
        return 0
      fi
    done
  done
  return 1
}

case "${1:-}" in
  candidates) candidates ;;
  check) check "${2:-}" ;;
  *) echo "usage: rc-soak.sh candidates | check [commit]" >&2; exit 2 ;;
esac
