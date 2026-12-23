#!/usr/bin/env bash
# Golden screenshots (#286): render the key screens at one fixed size and
# seed, and compare each with its committed golden in tests/golden/. The UI
# walk catches scrolling and the style lint catches stray fonts; this catches
# a layout that shifts, a colour that changes or a panel that renders blank.
#
#   scripts/golden.sh [--update] [--exe PATH] [--out DIR]
#
# --update  rewrite tests/golden/*.png from this build (an intended change:
#           look at the new PNGs, then commit them in the same PR)
# --exe     the game binary (default: builds and uses target/debug/leader)
# --out     where new shots and diff images go (default: target/golden)
#
# A shot "differs" when more than 0.1% of its pixels moved by more than a
# little (crates/game/src/bin/golden_diff.rs): enough to ignore rendering
# noise between machines, not enough to hide a 2px layout shift. Each
# failing screen leaves <name>.png (new) and <name>-diff.png (changes in red)
# in --out. Content changes move seed 3's path, so a PR that changes content,
# the sim or the game's look updates the goldens with --update.
# Linux needs a display: run it under `xvfb-run -a -s "-screen 0 1920x1200x24"`.
set -uo pipefail
cd "$(dirname "$0")/.."

update=false exe="" out="target/golden"
while [[ $# -gt 0 ]]; do
  case "$1" in
    --update) update=true; shift ;;
    --exe) exe="$2"; shift 2 ;;
    --out) out="$2"; shift 2 ;;
    *) echo "unknown argument $1"; exit 2 ;;
  esac
done
cargo build -q -p game --bins || exit 1
diff_tool="target/debug/golden-diff"
if [[ -z "$exe" ]]; then
  exe="target/debug/leader"
  [[ -f "$exe.exe" ]] && exe="$exe.exe"
fi
[[ -f "$diff_tool.exe" ]] && diff_tool="$diff_tool.exe"
golden="tests/golden"
mkdir -p "$out" "$golden"

# name | arguments [| areas to ignore, X,Y,W,H separated by ";"]. Each
# opened directly at 1280x800 (the laptop size). The title's bottom-right
# caption and the credits' version line carry the commit hash, which changes
# with every commit, so they are left out (the caption also shows through
# behind the cards opened from the title).
cap="600,770,680,30"
screens=(
  "title||$cap"
  "choose-start|--choose-start|$cap"
  "your-leader|--your-leader|$cap"
  "how-to-play|--how-to-play|$cap"
  "credits|--credits|$cap;540,575,200,24"
  "options|--options|$cap"
  "privacy|--privacy|$cap"
  "desk|--seed 3 --autoplay 2"
  "desk-picked|--seed 3 --autoplay 1 --select 0"
  "report|--seed 3 --autoplay 2 --report"
  "report-papers|--seed 3 --autoplay 2 --report --report-page papers"
  "phone|--seed 3 --autoplay 2 --phone"
  "ministries|--seed 3 --autoplay 2 --ministries"
  "pause|--seed 3 --autoplay 2 --pause"
  "election-night|--seed 3 --autoplay 60 --to-election --report --election-night --seats 0.5"
  "game-over|--seed 3 --autoplay 30 --report --form-default"
)

fail=0 changed=()
summary="$out/summary.md"
{ echo "# Golden screenshots"; echo; echo "| Screen | Result |"; echo "|---|---|"; } > "$summary"
for s in "${screens[@]}"; do
  IFS='|' read -r name args ignore <<<"$s"
  ignore_args=()
  IFS=';' read -ra rects <<<"${ignore:-}"
  for r in "${rects[@]}"; do ignore_args+=(--ignore "$r"); done
  # A fresh save folder per shot: an earlier shot's save would add a
  # "Continue" button to the title screen.
  save="$(mktemp -d)"
  # shellcheck disable=SC2086 # args is a list of flags
  LEADER_SAVE_DIR="$save" "$exe" $args --size 1280x800 --screenshot "$out/$name.png" > "$out/$name.log" 2>&1
  status=$?
  rm -rf "$save"
  if [[ $status -ne 0 || ! -f "$out/$name.png" ]]; then
    echo "FAIL $name: the game did not save a screenshot (see $out/$name.log)"
    echo "| $name | no screenshot |" >> "$summary"
    fail=1
    continue
  fi
  if $update; then
    if [[ -f "$golden/$name.png" ]] && "$diff_tool" "${ignore_args[@]}" "$golden/$name.png" "$out/$name.png" > /dev/null; then
      echo "same $name"
    else
      cp "$out/$name.png" "$golden/$name.png"
      echo "updated $name"
      changed+=("$name")
    fi
    continue
  fi
  if [[ ! -f "$golden/$name.png" ]]; then
    echo "FAIL $name: no golden at $golden/$name.png (run scripts/golden.sh --update)"
    echo "| $name | no golden |" >> "$summary"
    fail=1
    continue
  fi
  result="$("$diff_tool" "${ignore_args[@]}" "$golden/$name.png" "$out/$name.png" "$out/$name-diff.png")"
  case $? in
    0) echo "ok   $name"; echo "| $name | same |" >> "$summary" ;;
    1) echo "FAIL $name: $result"; echo "| $name | $result |" >> "$summary"; fail=1 ;;
    *) echo "FAIL $name: could not compare"; echo "| $name | could not compare |" >> "$summary"; fail=1 ;;
  esac
done

if $update; then
  [[ ${#changed[@]} -eq 0 ]] && echo "All goldens already match." || echo "Updated ${#changed[@]}: ${changed[*]}. Look at them, then commit tests/golden/."
  exit "$fail"
fi
if [[ $fail -ne 0 ]]; then
  echo
  echo "Screens differ from tests/golden/. New shots and red diff images are in $out."
  echo "If the change is intended, run scripts/golden.sh --update and commit tests/golden/."
fi
exit "$fail"
