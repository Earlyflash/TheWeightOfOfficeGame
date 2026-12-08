#!/usr/bin/env bash
# Checks site/data/features.toml (#265), the website's Features page: every
# card has all its fields, names a screenshot that exists in docs/screenshots/
# and a version that CHANGELOG.md has (or "unreleased"), and each area's
# cards sit together (the page's filter buttons follow them). Needs only bash and
# coreutils, so check.sh runs it everywhere and build-site.sh on Cloudflare.
set -euo pipefail
cd "$(dirname "$0")/.."
FILE=site/data/features.toml
fields=(title text shot alt area version)
errors=0
areas_seen=" "
last_area=""
fail() { echo "error: $FILE: $*" >&2; errors=$((errors + 1)); }

check_card() { # card number, then the card's field lines
  local n=$1; shift
  local -A got=()
  local line key val
  for line in "$@"; do
    key=${line%% =*}
    val=${line#*= \"}; val=${val%\"}
    got[$key]=$val
  done
  for key in "${fields[@]}"; do
    [[ -n ${got[$key]:-} ]] || fail "card $n has no $key"
  done
  if [[ -n ${got[shot]:-} && ! -f docs/screenshots/${got[shot]} ]]; then
    fail "card $n (${got[title]:-?}) names docs/screenshots/${got[shot]}, which doesn't exist"
  fi
  local a=${got[area]:-}
  if [[ -n $a && $a != "$last_area" ]]; then
    [[ $areas_seen == *" $a |"* ]] && fail "card $n (${got[title]:-?}): put the \"$a\" cards together"
    areas_seen+="$a | "
    last_area=$a
  fi
  local v=${got[version]:-}
  if [[ -n $v && $v != unreleased ]] && ! grep -qF "## [$v]" CHANGELOG.md; then
    fail "card $n (${got[title]:-?}) has version \"$v\", which CHANGELOG.md has no section for"
  fi
}

n=0
card=()
while IFS= read -r line || [[ -n $line ]]; do
  line=${line%$'\r'} # Windows checkouts have CRLF line endings
  case $line in
    '[[feature]]')
      ((n > 0)) && check_card "$n" "${card[@]}"
      n=$((n + 1)); card=() ;;
    [a-z]*' = "'*) ((n > 0)) && card+=("$line") ;;
  esac
done < "$FILE"
((n > 0)) && check_card "$n" "${card[@]}"
((n > 0)) || fail "no [[feature]] cards"
((errors == 0)) || exit 1
echo "$n feature cards OK"
