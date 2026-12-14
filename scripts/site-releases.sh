#!/usr/bin/env bash
# The website's release history (#266), run by scripts/build-site.sh.
# Writes one page per version in CHANGELOG.md into site/content/releases/,
# with that release's screenshots and downloads from its GitHub Release
# (#263 attaches the README screenshots as screenshot-<name>.png). Needs only
# bash, coreutils, awk, grep, sed and curl. Every file it writes is
# git-ignored. Design: docs/WEBSITE.md.
#
# The Releases API (public, unauthenticated) and the screenshots are cached
# in $SITE_RELEASE_CACHE (default site/.cache/releases). Without network, or
# with SITE_OFFLINE=1, it uses whatever the cache holds and otherwise falls
# back to the changelog alone: pages with no images, and downloads linking to
# the release's GitHub page.
set -euo pipefail
cd "$(dirname "$0")/.."

REPO=${SITE_REPO:-Earlyflash/TheWeightOfOfficeGame}
CACHE=${SITE_RELEASE_CACHE:-site/.cache/releases}
OUT=site/content/releases
SHOTS=site/static/releases
mkdir -p "$CACHE"
rm -rf "$OUT" "$SHOTS"
mkdir -p "$OUT" "$SHOTS"

# 1. Every release's asset URLs, one per line. The tag and file name are
#    both in the URL (.../releases/download/<tag>/<name>), so no JSON parser
#    is needed.
api="$CACHE/releases.json"
if [ "${SITE_OFFLINE:-0}" != 1 ] &&
  curl -fsSL -m 20 -H 'Accept: application/vnd.github+json' \
    -o "$api.new" "https://api.github.com/repos/$REPO/releases?per_page=100" 2>/dev/null; then
  mv "$api.new" "$api"
else
  rm -f "$api.new"
  echo "note: offline or GitHub Releases unreachable; release pages use the cache or the changelog alone" >&2
fi
assets="$CACHE/assets.txt"
if [ -f "$api" ]; then
  grep -oE "\"browser_download_url\": *\"https://github\.com/$REPO/releases/download/[^\"]+\"" "$api" \
    | sed -E 's/^.*"(https:[^"]+)"$/\1/' > "$assets" || true
else
  : > "$assets"
fi

# 2. Screenshots: fetched once per release (a release's assets never
#    change), then copied into the site.
{ grep -E '/screenshot-[^/]+\.png$' "$assets" || true; } | while read -r url; do
  rest=${url#*/releases/download/}
  tag=${rest%%/*}
  name=${rest#*/}
  file="$CACHE/$tag/$name"
  if [ ! -s "$file" ] && [ "${SITE_OFFLINE:-0}" != 1 ]; then
    mkdir -p "$CACHE/$tag"
    curl -fsSL -m 60 -o "$file.new" "$url" 2>/dev/null && mv "$file.new" "$file" || rm -f "$file.new"
  fi
done
for dir in "$CACHE"/v*/; do
  [ -d "$dir" ] || continue
  tag=$(basename "$dir")
  mkdir -p "$SHOTS/$tag"
  cp "$dir"screenshot-*.png "$SHOTS/$tag/" 2>/dev/null || true
done

# 3. The pages: the section, then one page per "## [x.y.z] - date" heading.
cat > "$OUT/_index.md" <<'EOF'
+++
title = "Release history"
description = "Every version of The Weight of Office, newest first, with what changed and how it looked."
template = "releases.html"
page_template = "release.html"
sort_by = "date"
[extra]
banner = "generated/renders/office-spring-day.png"
banner_alt = "The leader’s office on a spring morning, drawn by the game."
+++

Every version of the game so far, newest first. Each release has its own
page with what changed and the screenshots taken from that build, and you
can compare two versions side by side.
EOF

# Splits CHANGELOG.md into "<version> <date>" lines plus a body file each.
awk -v out="$OUT" '
  /^## \[[0-9]/ {
    if (file) close(file)
    v = $2; gsub(/[][]/, "", v); d = $4
    file = out "/" v ".body"; print v, d; next
  }
  /^## / { if (file) close(file); file = ""; next }
  /^\[[^]]+\]: / { next }
  file { print > file }
' CHANGELOG.md > "$OUT/versions.txt"

while read -r version date; do
  tag="v$version"
  body="$OUT/$version.body"
  count() { grep -cE "^- " <(awk -v h="### $1" '$0 == h {on=1; next} /^### / {on=0} on' "$body") || true; }
  shots=""
  for f in "$SHOTS/$tag"/screenshot-*.png; do
    [ -f "$f" ] || continue
    shots+="\"$(basename "$f")\", "
  done
  downloads=""
  while read -r url; do
    [ -n "$url" ] || continue
    downloads+="  [\"${url##*/}\", \"$url\"],"$'\n'
  done < <(grep -F "/releases/download/$tag/" "$assets" | grep -vE '/screenshot-[^/]+\.png$' || true)
  {
    printf '+++\ntitle = "v%s"\ndate = %s\npath = "releases/%s"\n' "$version" "$date" "$version"
    printf '[extra]\nversion = "%s"\nadded = %s\nchanged = %s\nfixed = %s\n' \
      "$version" "$(count Added)" "$(count Changed)" "$(count Fixed)"
    printf 'shots = [%s]\ndownloads = [\n%s]\n+++\n\n' "${shots%, }" "$downloads"
    cat "$body"
  } > "$OUT/$version.md"
  rm -f "$body"
done < "$OUT/versions.txt"

n=$(wc -l < "$OUT/versions.txt")
rm -f "$OUT/versions.txt"
echo "release history: $n versions, $(find "$SHOTS" -name '*.png' | wc -l) screenshots"
