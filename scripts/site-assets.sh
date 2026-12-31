#!/usr/bin/env bash
# Website assets that need the game itself (#264). Cloudflare's build
# machine can't build or run the game, so these are generated here and
# committed under site/static/generated/:
#   - palette.css: the game's palettes (`leader --export-palette css`);
#     a test in crates/game fails if it drifts from style.rs.
#   - renders/*.png: scenes drawn by the game (`--screenshot`).
# Run by hand or in the release commit. Headless boxes need xvfb-run
# (it is used automatically when there is no display).
#   - press/*.png: the press kit's full-HD screenshots, logo, key art and
#     large portraits (the last three by scripts/gen-press-art.py, which
#     needs Python with Pillow).
#   scripts/site-assets.sh            everything
#   scripts/site-assets.sh --press    the press kit's pictures only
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
if [ -z "${DISPLAY:-}${WAYLAND_DISPLAY:-}" ]; then RUN=(xvfb-run -a -s "-screen 0 1920x1200x24"); fi

# The press kit: 1920x1080 at 1.5x, so the words stay readable when an
# article shrinks the picture. `--expect` stops a content change from
# quietly swapping a shot for another screen.
press() { # name, then the game's arguments
  local name=$1 save; shift
  save=$(mktemp -d)
  mkdir -p "$OUT/press"
  LEADER_SAVE_DIR="$save" "${RUN[@]}" "$LEADER" --size 1280x720 --ui-scale 1.5 "$@" \
    --screenshot "$OUT/press/$name.png" >"$save/log" 2>&1 \
    || { echo "error: press shot $name failed:" >&2; tail -3 "$save/log" >&2; exit 1; }
  rm -rf "$save"
  echo "wrote $OUT/press/$name.png"
}
press_kit() {
  press desk           --seed 3 --autoplay 2 --select 0 --no-timers
  press accounts       --seed 772 --autoplay 5 --write interior --expect dilemma:protest_capital
  press secret         --seed 27 --autoplay 9 --select 0 --expect dilemma:three_ships
  press two-papers     --seed 6 --autoplay 6 --papers 1 --expect papers:2
  press crisis         --seed 14 --autoplay 8 --expect dilemma:ostrand_first_queue
  press question-time  --seed 3 --autoplay 3 --questions --select 1 --expect questions
  press budget         --seed 3 --autoplay 5 --budget tax:5,welfare:2,defence:4,infrastructure:4 --expect budget
  press great-projects --seed 3 --autoplay 2 --projects 0 --expect projects
  press newspaper      --seed 3 --autoplay 2 --report
  press election-night --seed 3 --autoplay 60 --to-election --report --election-night --seats 1
  press history        --seed 3 --autoplay 30 --report --form-default --over-page history --expect over
  python3 scripts/gen-press-art.py
}
if [ "${1:-}" = "--press" ]; then press_kit; exit 0; fi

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
press_kit
