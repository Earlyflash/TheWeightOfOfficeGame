#!/usr/bin/env bash
# Website assets that need the game itself (#264). Cloudflare's build
# machine can't build or run the game, so these are generated here and
# committed under site/static/generated/:
#   - palette.css: the game's palettes (`leader --export-palette css`);
#     a test in crates/game fails if it drifts from style.rs.
#   - renders/*.png: scenes drawn by the game (`--screenshot`).
# Run by hand or in the release commit. Headless boxes need xvfb-run
# (it is used automatically when there is no display).
#   scripts/site-assets.sh            palette and renders
#   scripts/site-assets.sh --palette  palette only (fast, no display)
set -euo pipefail
cd "$(dirname "$0")/.."

OUT=site/static/generated
mkdir -p "$OUT/renders"

cargo build --release -p game --quiet
LEADER=target/release/leader

"$LEADER" --export-palette css > "$OUT/palette.css"
echo "wrote $OUT/palette.css"
[ "${1:-}" = "--palette" ] && exit 0

RUN=()
if [ -z "${DISPLAY:-}${WAYLAND_DISPLAY:-}" ]; then RUN=(xvfb-run -a); fi

shot() { # name, then the game's arguments
  local name=$1; shift
  "${RUN[@]}" "$LEADER" --size 1600x900 "$@" --screenshot "$OUT/renders/$name.png" >/dev/null 2>&1
  echo "wrote $OUT/renders/$name.png"
}

# The empty office through the seasons and the hours (`--office-scene`).
for season in spring summer autumn winter; do
  for light in day night; do
    shot "office-$season-$light" --office-scene "$season,$light"
  done
done
shot office-autumn-dusk --office-scene autumn,dusk
shot office-winter-dawn --office-scene winter,dawn
# Calder's parliament buildings at dusk, for the homepage (`--title-scene`).
for b in old-assembly river-hall spire-palace glass-forum high-senate; do
  shot "parliament-$b" --title-scene --title-building "$b"
done
# The title screen's palace, and the cabinet room mid-debate.
shot title           --seed 3
shot cabinet-room    --seed 3 --cabinet-room
