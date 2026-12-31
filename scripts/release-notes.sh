#!/usr/bin/env bash
# Print the CHANGELOG.md section for one version, for use as release notes.
#   scripts/release-notes.sh 0.1.0      (a leading "v" is accepted too)
# After it comes the test bots' table for that release
# (scripts/bot-results.sh), if it was recorded and jq is there to read it.
# Exits 1 if the section is missing or has no entries (headings alone don't
# count).
set -euo pipefail
cd "$(dirname "$0")/.."
VERSION="${1:?usage: release-notes.sh <version>}"
VERSION="${VERSION#v}"
notes="$(awk -v v="$VERSION" '
  /^## \[/ { if (found) exit; if (index($0, "## [" v "]") == 1) { found = 1; next } }
  found && /^\[[^]]+\]: / { exit }
  found { print }
' CHANGELOG.md)"
# Trim leading/trailing blank lines.
notes="$(printf '%s\n' "$notes" | sed -e '/./,$!d' | sed -e ':a' -e '/^\n*$/{$d;N;ba' -e '}')"
if ! grep -q '^- [^[:space:]]' <<<"$notes"; then
  echo "error: CHANGELOG.md has no entries under '## [$VERSION]'." >&2
  echo "Run scripts/prepare-release.sh $VERSION first (see RELEASING.md)." >&2
  exit 1
fi
printf '%s\n' "$notes"
if [[ -x scripts/bot-results.sh ]] && command -v jq > /dev/null; then
  table="$(scripts/bot-results.sh table "$VERSION")"
  [[ -z "$table" ]] || printf '\n%s\n' "$table"
fi
