#!/usr/bin/env bash
# Withdraw a broken release (#287): point "latest", and so the website's
# download button, back at the newest good release, then mark the broken one
# as a pre-release with a warning at the top of its notes. Never deletes a
# release, a file or a tag, and is safe to run twice.
#   scripts/rollback-release.sh <bad-tag> [--reason "text for testers"] [--dry-run]
# Normally run by .github/workflows/rollback.yml; see RELEASING.md, "Rolling
# back a bad release". Needs gh (signed in, or GH_TOKEN) and jq.
set -euo pipefail

REPO="${GITHUB_REPOSITORY:-Earlyflash/TheWeightOfOfficeGame}"
MARK="<!-- rolled-back -->"
usage='usage: rollback-release.sh <bad-tag> [--reason "text"] [--dry-run]'
die() { echo "error: $*" >&2; exit 1; }

bad="" reason="" dry=0
while [[ $# -gt 0 ]]; do
  case "$1" in
    --dry-run) dry=1 ;;
    --reason) [[ $# -ge 2 ]] || die "$usage"; reason="$2"; shift ;;
    -*) die "$usage" ;;
    *) [[ -z "$bad" ]] || die "$usage"; bad="$1" ;;
  esac
  shift
done
[[ -n "$bad" ]] || die "$usage"
reason="$(tr -s '\r\n' '  ' <<<"$reason" | sed 's/^ *//; s/ *$//')"

releases="$(gh api "repos/$REPO/releases?per_page=100")"
release="$(jq -c --arg t "$bad" 'map(select(.tag_name == $t and (.draft | not))) | first // empty' <<<"$releases")"
[[ -n "$release" ]] || die "there is no published release $bad."
bad_id="$(jq -r .id <<<"$release")"

# The newest other vX.Y.Z that is a full release and has files to download.
good="$(jq -c --arg t "$bad" '
  map(select(.tag_name != $t and (.draft | not) and (.prerelease | not)
             and (.tag_name | test("^v[0-9]+\\.[0-9]+\\.[0-9]+$"))
             and (.assets | length > 0)))
  | sort_by(.tag_name[1:] | split(".") | map(tonumber)) | last // empty' <<<"$releases")"
[[ -n "$good" ]] || die "there is no other good release to point testers at; publish a fixed one instead. Nothing was changed."
good_id="$(jq -r .id <<<"$good")"
good_tag="$(jq -r .tag_name <<<"$good")"

echo "Withdraw $bad; latest becomes $good_tag."
if [[ "$dry" == 1 ]]; then echo "Dry run: nothing was changed."; exit 0; fi

# Latest moves first, so testers are never left without a good download if
# the second step fails.
gh api -X PATCH "repos/$REPO/releases/$good_id" -f make_latest=true --silent

# The warning is added once; a second run keeps the notes as they are.
jq --arg mark "$MARK" --arg bad "$bad" --arg good "$good_tag" --arg reason "$reason" \
  --arg url "https://github.com/$REPO/releases/tag/$good_tag" '
  (.body // "") as $body
  | { prerelease: true, make_latest: "false",
      body: (if $body | contains($mark) then $body else
        $mark + "\n> [!WARNING]\n> **\($bad) has been withdrawn: please don'\''t use it.**"
        + (if $reason == "" then "" else " " + $reason end)
        + "\n> Download [\($good)](\($url)) instead.\n\n" + $body end) }' <<<"$release" |
  gh api -X PATCH "repos/$REPO/releases/$bad_id" --input - --silent

# Ask GitHub rather than trust the two calls; it can take a moment.
for _ in 1 2 3 4 5; do
  latest="$(gh api "repos/$REPO/releases/latest" --jq .tag_name)"
  if [[ "$latest" == "$good_tag" ]]; then
    echo "Done: $bad is withdrawn and the latest release is $good_tag."
    exit 0
  fi
  sleep "${ROLLBACK_WAIT:-3}"
done
die "$bad is marked as withdrawn, but GitHub still says the latest release is $latest, not $good_tag."
