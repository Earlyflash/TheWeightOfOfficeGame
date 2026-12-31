#!/usr/bin/env bash
# Builds the website (#264) into site/public. Cloudflare Workers Builds runs
# this as the build command, so it needs nothing but bash, coreutils, curl, git and zola
# (downloaded below, pinned, when it isn't installed). Anything that needs the game itself
# comes from scripts/site-assets.sh and is already committed in
# site/static/generated/. Design and setup: docs/WEBSITE.md.
#   scripts/build-site.sh           build site/public
#   scripts/build-site.sh --serve   gather sources, then `zola serve`
# SITE_BASE_URL=http://localhost:8000 builds a copy to preview elsewhere.
set -euo pipefail
cd "$(dirname "$0")/.."
SITE=site

# Cloudflare's Workers Builds image has no zola (unlike Pages, it ignores
# ZOLA_VERSION), so fetch the pinned Linux binary when zola isn't installed.
# Bump ZOLA_VERSION and ZOLA_SHA256 together.
ZOLA_VERSION=0.23.6
ZOLA_SHA256=8f5132b3522412d04e395e0b25f6d68613ad272a873e54a2b3ebf664873024a4
if ! command -v zola >/dev/null; then
  if [ "$(uname -sm)" != "Linux x86_64" ]; then
    echo "error: install zola $ZOLA_VERSION (https://www.getzola.org/)" >&2
    exit 1
  fi
  bin=$(mktemp -d)
  tgz="$bin/zola.tar.gz"
  echo "Downloading zola $ZOLA_VERSION"
  curl -fsSL -o "$tgz" \
    "https://github.com/getzola/zola/releases/download/v$ZOLA_VERSION/zola-v$ZOLA_VERSION-x86_64-unknown-linux-gnu.tar.gz"
  echo "$ZOLA_SHA256  $tgz" | sha256sum -c --quiet -
  tar -xzf "$tgz" -C "$bin" zola
  PATH="$bin:$PATH"
fi

# Pages generated from the repo's own docs, so they never drift.
page() { # source, output, title, description, banner
  local src=$1 out=$2
  {
    printf '+++\ntitle = "%s"\ndescription = "%s"\npath = "%s"\n[extra]\nbanner = "%s"\n+++\n\n' \
      "$3" "$4" "$(basename "$out" .md)" "$5"
    # Drop the document's own H1: the page template prints the title.
    sed '1{/^# /d}' "$src"
  } > "$SITE/content/$out"
}
page docs/PRIVACY.md privacy.md "Privacy" \
  "What The Weight of Office collects, only if you say yes." "generated/renders/office-winter-night.png"
page docs/TESTERS.md testers.md "Testers" \
  "Installing the tester builds, saves, and reporting bugs." "generated/renders/office-summer-day.png"
page docs/HOW_WE_BUILD.md how-we-build.md "How we build the game" \
  "How an idea becomes part of the game, and what happens to yours." "generated/renders/parliament-old-assembly.png"
# Its pictures are served by the site; its links to other files go to GitHub.
sed -i -E -e 's#\]\(images/how-we-build/#](/how-we-build-art/#g' \
  -e 's#\]\(\.\./#](https://github.com/Earlyflash/TheWeightOfOfficeGame/blob/main/#g' \
  -e 's#\]\(([A-Z_]+\.md)#](https://github.com/Earlyflash/TheWeightOfOfficeGame/blob/main/docs/\1#g' \
  "$SITE/content/how-we-build.md"
mkdir -p "$SITE/static/how-we-build-art"
cp docs/images/how-we-build/*.png "$SITE/static/how-we-build-art/"

# Self-hosted fonts (OFL), portraits and screenshots, copied from the game.
mkdir -p "$SITE/static/fonts" "$SITE/static/cast" "$SITE/static/shots" "$SITE/data"
cp crates/game/assets/fonts/* "$SITE/static/fonts/"
cp content/portraits/*.png content/portraits/CREDITS.md "$SITE/static/cast/"
cp docs/screenshots/*.png "$SITE/static/shots/"
cp content/world.toml "$SITE/data/world.toml"

# Features page: check the cards, and note the latest release for its
# "New in" badges (the first version heading in CHANGELOG.md).
scripts/check-site-features.sh > /dev/null
latest=$(grep -m1 -oE '^## \[[0-9][^]]*\]' CHANGELOG.md | tr -d '#[] ' || true)
printf 'latest = "%s"\n' "$latest" > "$SITE/data/release.toml"

# Release history (#266): a page per version in CHANGELOG.md, with each
# release's downloads and its tag's screenshots from GitHub (cached; offline it falls
# back to the changelog alone).
scripts/site-releases.sh

# Numbers for the press kit, counted from the content so they never drift.
printf 'dilemmas = %s\noptions = %s\n' \
  "$(cat content/dilemmas/*.toml | grep -c '^\[\[dilemma\]\]')" \
  "$(cat content/dilemmas/*.toml | grep -c '^\[\[dilemma\.options\]\]')" > "$SITE/data/counts.toml"

# Press kit: check that its pictures exist, then zip them in folders with
# the page's words. Not docs/screenshots/, which grows with every UI PR and
# passed Cloudflare's file limit.
BASE=${SITE_BASE_URL:-https://theweightofoffice.com}
kit=$(mktemp -d)
dir="$kit/the-weight-of-office-press-kit"
gen="$SITE/static/generated"
mkdir -p "$dir/screenshots" "$dir/scenes" "$dir/characters" "$dir/logo-and-key-art"
for f in $(tr -d '\r' < "$SITE/data/press.toml" \
  | awk '/^\[\[/ { kind = $0 } /^file = / { gsub(/"/, "", $3); print (kind == "[[shot]]" ? "press/" : "renders/") $3 }'); do
  [ -f "$gen/$f.png" ] || { echo "error: the press kit names $gen/$f.png, which doesn't exist" >&2; exit 1; }
  case $f in press/*) cp "$gen/$f.png" "$dir/screenshots/" ;; esac
done
cp "$gen"/renders/*.png "$dir/scenes/"
cp "$gen"/press/cast/*.png "$dir/characters/"
cp "$gen"/press/logo-*.png "$gen"/press/key-art-*.png "$dir/logo-and-key-art/"
{
  printf '# The Weight of Office: press kit\n\n'
  tr -d '\r' < "$SITE/data/press.toml" \
    | sed -nE 's/^name = "(.*)"$/- **\1:** /p; /^\[\[shot/q; s/^text = "(.*)"$/\1/p' | paste -d '' - -
  printf -- '- **Website:** %s\n- **Source code:** https://github.com/Earlyflash/TheWeightOfOfficeGame\n' "$BASE"
  tr -d '\r' < "$SITE/content/press.md" | sed -E "1,/^path/d; /^\+\+\+\$/d; s#\]\(/#](${BASE%/}/#g" \
    | awk '/^<!--split-->$/ { n++; print (n == 1 ? "# Questions and answers" : "# Using this material"); next } { print }'
} > "$dir/press-kit.md"
rm -f "$SITE/static/presskit.zip"
if command -v zip >/dev/null; then
  (cd "$kit" && zip -qr presskit.zip the-weight-of-office-press-kit)
elif command -v python3 >/dev/null; then
  (cd "$kit" && python3 -m zipfile -c presskit.zip the-weight-of-office-press-kit)
else
  echo "error: no zip or python3 to pack the press kit" >&2; exit 1
fi
mv "$kit/presskit.zip" "$SITE/static/presskit.zip"
printf 'zip_mb = "%s"\n' "$(($(wc -c < "$SITE/static/presskit.zip") / 1048576 + 1))" >> "$SITE/data/counts.toml"
rm -rf "$kit"

cd "$SITE"
if [ "${1:-}" = "--serve" ]; then exec zola serve; fi
zola build --base-url "$BASE"

# No external requests: the only absolute URLs allowed are the site's own,
# GitHub links, and the standard namespaces in inline SVG.
bad=$(grep -rhoE "https?://[^\"' )<>]+" public --include='*.html' --include='*.css' --include='*.js' \
  | grep -vF "$BASE" \
  | grep -vE '^https://github\.com/Earlyflash/' \
  | grep -vE '^http://www\.w3\.org/' | sort -u || true)
if [ -n "$bad" ]; then
  echo "error: the site links to outside URLs (no third-party requests allowed):" >&2
  echo "$bad" >&2
  exit 1
fi
# Cloudflare Workers refuses to deploy any file over 25 MiB.
big=$(find public -type f -size +26214400c)
if [ -n "$big" ]; then
  echo "error: over Cloudflare's 25 MiB limit for one file:" >&2
  echo "$big" >&2
  exit 1
fi
echo "site built in site/public"
