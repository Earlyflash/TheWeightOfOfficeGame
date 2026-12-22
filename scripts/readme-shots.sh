#!/usr/bin/env bash
# Regenerate the README's screenshots (#263) from the current build, so the
# repo's front page always shows the game as it is.
#
#   scripts/readme-shots.sh [--exe PATH] [--check]
#
# --exe    the game binary (default: builds and uses target/debug/leader)
# --check  render into a temporary folder and report what would change,
#          without touching docs/images/readme/ or README.md
#
# Each shot uses a fixed seed and size, so the same build gives the same
# images. A shot is written to docs/images/readme/<name>.png, optimised
# losslessly with oxipng when it is installed, and only replaces the old file
# when the bytes differ. README.md's "Screenshots from vX.Y.Z" line is set
# from Cargo.toml's version.
#
# A shot that fails to render keeps the old image and prints a warning (also
# to the GitHub run summary): a broken screenshot never blocks a release, so
# the script exits 0 unless it couldn't build or find the game at all.
# Linux needs a display: run it under `xvfb-run -a -s "-screen 0 1920x1200x24"`.
set -uo pipefail
cd "$(dirname "$0")/.."

exe="" check=false
while [[ $# -gt 0 ]]; do
  case "$1" in
    --exe) exe="$2"; shift 2 ;;
    --check) check=true; shift ;;
    *) echo "unknown argument $1" >&2; exit 2 ;;
  esac
done
if [[ -z "$exe" ]]; then
  cargo build -q -p game || { echo "error: the game didn't build" >&2; exit 1; }
  exe="target/debug/leader"
  [[ -f "$exe.exe" ]] && exe="$exe.exe"
fi
[[ -x "$exe" ]] || { echo "error: no game binary at $exe" >&2; exit 1; }

# name | alt text | arguments. The first is the README's hero shot. Every
# shot is 1280x800, the size most testers play at.
shots=(
  "desk|A dilemma on the desk: a minister briefs you while the cabinet argues for and against each option|--seed 3 --autoplay 2 --select 0 --no-timers"
  "cabinet-room|The cabinet room: ministers around the table argue over the dilemma in speech bubbles|--seed 3 --autoplay 2 --cabinet-room --scene-time 4"
  "newspaper|The morning papers report on your decision and how the country took it|--seed 3 --autoplay 2 --report"
  "ministries|The ministries overview: each department's state as its minister reports it|--seed 3 --autoplay 6 --ministries"
  "election-night|Election night: the seats fill in as the count comes in|--seed 3 --autoplay 60 --to-election --report --election-night --seats 1"
  "decision-map|The game-over card's decision map: every choice you made and where it led|--seed 3 --autoplay 25 --report --form-default --decision-map"
)

dest="docs/images/readme"
work="$(mktemp -d)"
save="$(mktemp -d)"
trap 'rm -rf "$work" "$save"' EXIT
# A throwaway save folder, so the tester's own settings never change a shot.
export LEADER_SAVE_DIR="$save"
mkdir -p "$dest"

warn() {
  echo "::warning::readme-shots: $1"
  [[ -n "${GITHUB_STEP_SUMMARY:-}" ]] && echo "- ⚠️ README screenshot: $1" >> "$GITHUB_STEP_SUMMARY"
  return 0
}

render() { # name args -> 0 if $work/<name>.png rendered cleanly
  local name="$1" args="$2" shot="$work/$1.png"
  rm -f "$shot"
  # A fresh save folder per shot, so no shot inherits another's settings.
  LEADER_SAVE_DIR="$(mktemp -d -p "$save")"
  export LEADER_SAVE_DIR
  # shellcheck disable=SC2086 # word-splitting the argument list is the point
  timeout 180 "$exe" $args --size 1280x800 --screenshot "$shot" > "$work/$name.log" 2>&1 &&
    [[ -s "$shot" ]] && ! grep -qE "panicked|^Error:" "$work/$name.log" || return 1
  if command -v oxipng > /dev/null; then oxipng -q -o 4 --strip safe "$shot" || true; fi
}

changed=0 failed=0
for s in "${shots[@]}"; do
  IFS='|' read -r name _alt args <<< "$s"
  if ! render "$name" "$args"; then
    warn "$name didn't render, keeping the old image ($(grep -m1 -E 'panicked|^Error:' "$work/$name.log" || echo 'no screenshot'))"
    failed=$((failed + 1))
    continue
  fi
  # A frame very occasionally lands a few pixels differently. Render a
  # changed shot once more: if that matches the committed image, the build
  # hasn't really changed it, so the repo doesn't churn.
  if ! cmp -s "$work/$name.png" "$dest/$name.png" && [[ -f "$dest/$name.png" ]]; then
    cp "$work/$name.png" "$work/$name.first.png"
    render "$name" "$args" && cmp -s "$work/$name.png" "$dest/$name.png" ||
      cp "$work/$name.first.png" "$work/$name.png"
  fi
  if cmp -s "$work/$name.png" "$dest/$name.png"; then
    echo "  $name: unchanged"
  else
    echo "  $name: updated"
    changed=$((changed + 1))
    $check || cp "$work/$name.png" "$dest/$name.png"
  fi
done

# The README's version line, between its markers.
version="$(awk '/^\[workspace.package\]/{p=1;next} /^\[/{p=0} p && /^version = /{gsub(/"/,"",$3); print $3; exit}' Cargo.toml)"
line="Screenshots from v$version."
if ! grep -qxF "$line" README.md; then
  echo "  README: version line -> v$version"
  changed=$((changed + 1))
  if ! $check; then
    awk -v line="$line" '
      /<!-- readme-shots:version -->/ { print; print line; skip = 1; next }
      /<!-- \/readme-shots:version -->/ { skip = 0 }
      !skip { print }' README.md > "$work/README.md" && cat "$work/README.md" > README.md
  fi
fi

echo "${#shots[@]} README screenshots: $changed changed, $failed failed to render."
exit 0
