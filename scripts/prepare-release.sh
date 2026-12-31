#!/usr/bin/env bash
# Prepare a release commit. Everything PRs used to edit (and conflict on) is
# done here, once:
#   1. fold the changelog fragments in changes/ (plus anything still under
#      "Unreleased") into a new CHANGELOG.md section for this version and
#      today's date, and delete the fragments;
#   2. tighten the RATCHET values in balance.toml to what the content now
#      achieves (only ever tighter, never past the target), and record how
#      the bots did for the website and the release notes
#      (scripts/bot-results.sh, #707);
#   3. regenerate docs/DECISION_TREE.md;
#   4. set the workspace version in Cargo.toml / Cargo.lock;
#   5. write this release's save, replay and settings fixtures into
#      tests/fixtures/saves/v<version>/, which later builds must still load.
#   scripts/prepare-release.sh 0.1.0
# First it warns loudly if the commit being released has no green
# release-candidate soak from the last 24 hours (scripts/rc-soak.sh).
# It only edits files; commit, PR and tag by hand (see RELEASING.md).
set -euo pipefail
cd "$(dirname "$0")/.."
VERSION="${1:?usage: prepare-release.sh <version>}"
VERSION="${VERSION#v}"
if ! [[ "$VERSION" =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$ ]]; then
  echo "error: '$VERSION' is not SemVer (e.g. 0.1.0 or 0.2.0-rc.1)" >&2; exit 1
fi
if grep -q "^## \[$VERSION\]" CHANGELOG.md; then
  echo "error: CHANGELOG.md already has a section for $VERSION" >&2; exit 1
fi
if ! grep -q '^## \[Unreleased\]' CHANGELOG.md; then
  echo "error: CHANGELOG.md has no '## [Unreleased]' section" >&2; exit 1
fi
command -v jq > /dev/null || { echo "error: prepare-release.sh needs jq" >&2; exit 1; }
# Has this build soaked (#283, .github/workflows/rc-soak.yml)? Warn rather than
# refuse: the soak rides on GitHub's cron, which is often late, and release.yml
# still tests the packages before publishing them.
soak=0
scripts/rc-soak.sh check HEAD || soak=$?
if [[ "$soak" -ne 0 ]]; then
  if [[ "$soak" -eq 1 ]]; then why="no green release-candidate soak of these game files in the last ${SOAK_HOURS:-24} hours"
  else why="couldn't ask GitHub whether this build has soaked (is gh signed in?)"; fi
  msg="NOT SOAKED: $why. Run Actions > Release candidate soak first, or release knowing nobody has tried this build."
  printf '\n\033[1;31m!!! %s\033[0m\n\n' "$msg" >&2
  if [[ -n "${GITHUB_ACTIONS:-}" ]]; then
    echo "::warning title=Release not soaked::$msg"
    echo "**Warning:** $msg" >> "${GITHUB_STEP_SUMMARY:-/dev/null}"
  fi
fi

DATE="$(date -u +%Y-%m-%d)"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

# 1. Changelog. Entries left under Unreleased by hand count as one more fragment.
awk '/^## \[Unreleased\]/ { f = 1; next } f && /^## \[/ { exit } f' CHANGELOG.md > "$tmp/unreleased.md"
shopt -s nullglob
fragments=()
for f in changes/*.md; do
  [[ "$(basename "$f")" == README.md ]] || fragments+=("$f")
done
scripts/changelog.sh "$tmp/unreleased.md" "${fragments[@]}" > "$tmp/notes.md"
if [[ -z "$(tr -d '[:space:]' < "$tmp/notes.md")" ]]; then
  echo "error: nothing to release: no fragments in changes/ and nothing under Unreleased" >&2
  exit 1
fi
awk -v v="$VERSION" -v d="$DATE" -v notes="$tmp/notes.md" '
  !done && /^## \[Unreleased\]/ {
    print; print ""; print "## [" v "] - " d; print ""
    while ((getline line < notes) > 0) print line
    print ""
    done = 1; skip = 1; next
  }
  skip && /^## \[/ { skip = 0 }
  !skip { print }
' CHANGELOG.md > "$tmp/CHANGELOG.md"
mv "$tmp/CHANGELOG.md" CHANGELOG.md
# `git commit -a` picks up the deletions.
[[ ${#fragments[@]} -eq 0 ]] || rm -f -- "${fragments[@]}"

# The website's feature cards that arrived since the last release.
sed -i "s/^version = \"unreleased\"/version = \"$VERSION\"/" site/data/features.toml

# 2. Balance ratchet, at the same runs and seed as scripts/check.sh.
cargo build --release -q -p polsim
./target/release/polsim balance --runs "${BALANCE_RUNS:-3000}" --tighten --check --json > "$tmp/balance.json"
scripts/bot-results.sh add "$VERSION" "$DATE" "$tmp/balance.json"

# 3. Decision tree.
scripts/gen-docs.sh > /dev/null

# 4. Workspace version (the first `version = ` under [workspace.package]).
awk -v v="$VERSION" '
  /^\[workspace.package\]/ { inpkg = 1 }
  /^\[/ && !/^\[workspace.package\]/ { inpkg = 0 }
  inpkg && !set && /^version = / { print "version = \"" v "\""; set = 1; next }
  { print }
' Cargo.toml > "$tmp/Cargo.toml"
mv "$tmp/Cargo.toml" Cargo.toml
cargo update --workspace --quiet

# 5. Save fixtures (#285): later builds load these in check.sh.
fixtures="tests/fixtures/saves/v$VERSION"
rm -rf "$fixtures"
SAVE_FIXTURE_DIR="$PWD/$fixtures" cargo test -q -p sim --test fixtures -- --ignored write_release_fixtures > /dev/null
SAVE_FIXTURE_DIR="$PWD/$fixtures" cargo test -q -p game -- --ignored settings::tests::write_release_fixtures > /dev/null
scripts/release-notes.sh "$VERSION" > /dev/null
echo "Prepared $VERSION ($DATE): changelog, balance.toml ratchet, test-bot results, decision tree, version, save fixtures."
echo "Review 'git diff', then commit as:"
echo "  admin: release v$VERSION"
