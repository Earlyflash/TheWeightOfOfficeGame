#!/usr/bin/env bash
# The website's release history (#266), run by scripts/build-site.sh.
# Writes one page per version in CHANGELOG.md into site/content/releases/,
# with that release's downloads from its GitHub Release and its screenshots
# from the repo itself: the README pictures (docs/images/readme/, #263) as
# they were at the release's tag. Needs only bash, coreutils, awk, grep, sed,
# curl and git. Every file it writes is git-ignored. Design: docs/WEBSITE.md.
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

# Releases withdrawn by scripts/rollback-release.sh (#287): a plain vX.Y.Z
# marked as a pre-release. tag_name comes before prerelease in each release,
# and quotes inside the notes are escaped, so they can't match.
withdrawn="$CACHE/withdrawn.txt"
if [ -f "$api" ]; then
  { grep -oE '"(tag_name": *"[^"]+"|prerelease": *(true|false))' "$api" || true; } \
    | awk -F'"' '$2 == "tag_name" { tag = $4; next } /true/ && tag ~ /^v[0-9]+\.[0-9]+\.[0-9]+$/ { print tag }' > "$withdrawn"
else
  : > "$withdrawn"
fi

# Each release's own SHA256SUMS.txt, for the checksums beside its downloads.
if [ "${SITE_OFFLINE:-0}" != 1 ]; then
  while read -r url; do
    tag=${url%/*}
    tag=${tag##*/}
    sums="$CACHE/sums-$tag.txt"
    if curl -fsSL -m 20 -o "$sums.new" "$url"; then
      mv "$sums.new" "$sums"
    else
      rm -f "$sums.new"
      echo "warning: could not read $tag's checksums; using the cache" >&2
    fi
  done < <(grep '/SHA256SUMS\.txt$' "$assets" || true)
fi

# 2. Screenshots: the README pictures at each tag, cached as
#    <tag>/screenshot-<name>.png, then copied into the site. The build's own
#    checkout may be shallow and without tags, so the tags are fetched into a
#    small bare repo in the cache, without history or file contents; only the
#    pictures themselves are then downloaded. A tag that moved is read again.
if [ "${SITE_OFFLINE:-0}" != 1 ]; then
  export GIT_TERMINAL_PROMPT=0
  git="$CACHE/tags.git"
  [ -d "$git" ] || git init -q --bare "$git"
  git -C "$git" config remote.origin.url "https://github.com/$REPO.git"
  if timeout 120 git -C "$git" fetch -q --no-tags --depth=1 --filter=blob:none \
    origin '+refs/tags/v*:refs/tags/v*'; then
    for tag in $(git -C "$git" tag --list 'v*'); do
      new="$CACHE/new-shots"
      rm -rf "$new"
      mkdir -p "$new"
      ok=1
      while read -r path; do
        [[ $path == *.png ]] || continue
        timeout 60 git -C "$git" show "$tag:$path" > "$new/screenshot-${path##*/}" || ok=0
      done < <(git -C "$git" ls-tree --name-only "$tag" docs/images/readme/)
      if [ "$ok" = 1 ]; then
        rm -rf "${CACHE:?}/$tag"
        mv "$new" "$CACHE/$tag"
      else
        rm -rf "$new"
        echo "warning: could not read $tag's screenshots; using the cache" >&2
      fi
    done
  else
    echo "warning: could not fetch the release tags; screenshots come from the cache" >&2
  fi
fi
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

latest=""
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
    sum=""
    if [ -f "$CACHE/sums-$tag.txt" ]; then
      sum=$(awk -v f="${url##*/}" '$2 == f && $1 ~ /^[0-9a-f]+$/ && length($1) == 64 { print $1; exit }' "$CACHE/sums-$tag.txt")
    fi
    downloads+="  [\"${url##*/}\", \"$url\", \"$sum\"],"$'\n'
    # v0.0.6 and v0.0.7 also carry their screenshots as release files.
  done < <(grep -F "/releases/download/$tag/" "$assets" | grep -vE '/screenshot-[^/]+\.png$' || true)
  gone=false
  if grep -qxF "$tag" "$withdrawn"; then
    gone=true
  elif [ -z "$latest" ]; then
    latest="$version"
  fi
  {
    printf '+++\ntitle = "v%s"\ndate = %s\npath = "releases/%s"\n' "$version" "$date" "$version"
    printf '[extra]\nversion = "%s"\nadded = %s\nchanged = %s\nfixed = %s\n' \
      "$version" "$(count Added)" "$(count Changed)" "$(count Fixed)"
    printf 'withdrawn = %s\n' "$gone"
    printf 'shots = [%s]\ndownloads = [\n%s]\n+++\n\n' "${shots%, }" "$downloads"
    cat "$body"
  } > "$OUT/$version.md"
  rm -f "$body"
done < "$OUT/versions.txt"

# The newest version not withdrawn: the "Latest" tag, and where a withdrawn
# release's page sends people.
printf 'version = "%s"\n' "$latest" > site/data/latest.toml

n=$(wc -l < "$OUT/versions.txt")
rm -f "$OUT/versions.txt"
echo "release history: $n versions, $(find "$SHOTS" -name '*.png' | wc -l) screenshots"
