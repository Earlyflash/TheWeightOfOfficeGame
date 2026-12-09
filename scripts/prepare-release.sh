#!/usr/bin/env bash
# Prepare a release commit. Everything PRs used to edit (and conflict on) is
# done here, once:
#   1. fold the changelog fragments in changes/ (plus anything still under
#      "Unreleased") into a new CHANGELOG.md section for this version and
#      today's date, and delete the fragments;
#   2. tighten the RATCHET values in balance.toml to what the content now
#      achieves (only ever tighter, never past the target);
#   3. regenerate docs/DECISION_TREE.md;
#   4. set the workspace version in Cargo.toml / Cargo.lock;
#   5. write this release's save, replay and settings fixtures into
#      tests/fixtures/saves/v<version>/, which later builds must still load.
#   scripts/prepare-release.sh 0.1.0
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
./target/release/polsim balance --runs "${BALANCE_RUNS:-3000}" --tighten --check > /dev/null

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
echo "Prepared $VERSION ($DATE): changelog, balance.toml ratchet, decision tree, version, save fixtures."
echo "Review 'git diff', then commit as:"
echo "  admin: release v$VERSION"
