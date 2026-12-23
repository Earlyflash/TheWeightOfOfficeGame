#!/usr/bin/env bash
# Play the real game by hand from a headless box: start it on a private
# virtual display, send it real mouse and keyboard input, and take
# screenshots of the live window. Unlike --autoplay, --select and the UI
# walk, this goes through the same clicks a player makes.
#
#   scripts/playtest.sh start [game arguments]   e.g. start --seed 3
#   scripts/playtest.sh click X Y [NAME]         left click, then screenshot
#   scripts/playtest.sh move X Y [NAME]          hover, then screenshot
#   scripts/playtest.sh key KEY [NAME]           e.g. key Escape (xdotool names)
#   scripts/playtest.sh type TEXT [NAME]
#   scripts/playtest.sh scroll up|down [NAME]
#   scripts/playtest.sh shot [NAME]
#   scripts/playtest.sh status | stop
#
# X and Y are pixels in the screenshot. Each action waits PLAYTEST_WAIT
# seconds (default 0.8) for the screen to settle, then saves
# target/playtest/NAME.png (default: a running number) and prints its path.
# PLAYTEST_SIZE sets the window (default 1280x800). PLAYTEST_DIR sets the
# folder, so two sessions can run at once. Saves and settings go in that
# folder, never the player's own. See docs/PLAYTEST.md.
set -euo pipefail
cd "$(dirname "$0")/.."

dir="${PLAYTEST_DIR:-target/playtest}"
size="${PLAYTEST_SIZE:-1280x800}"
wait="${PLAYTEST_WAIT:-0.8}"
cmd="${1:-help}"
[[ $# -gt 0 ]] && shift

die() { echo "playtest: $*" >&2; exit 1; }
alive() { [[ -s "$dir/$1.pid" ]] && kill -0 "$(cat "$dir/$1.pid")" 2>/dev/null; }

stop_one() {
  if alive "$1"; then
    local pid
    pid="$(cat "$dir/$1.pid")"
    kill "$pid" 2>/dev/null || true
    for _ in $(seq 30); do kill -0 "$pid" 2>/dev/null || break; sleep 0.1; done
  fi
  rm -f "$dir/$1.pid"
}

need_game() {
  if ! alive game; then
    tail -n 5 "$dir/game.log" 2>/dev/null >&2 || true
    die "the game isn't running (start it first; its last output is above)"
  fi
  DISPLAY=":$(cat "$dir/display")"
  export DISPLAY
}

shot() {
  local name="${1:-}" n
  if [[ -z "$name" ]]; then
    n=$(( $(cat "$dir/count" 2>/dev/null || echo 0) + 1 ))
    echo "$n" > "$dir/count"
    name="$(printf '%03d' "$n")"
  fi
  sleep "$wait"
  need_game # it may have crashed on the last input
  import -window root "$dir/$name.png"
  echo "$dir/$name.png"
}

case "$cmd" in
  start)
    for tool in Xvfb xdotool import; do
      command -v "$tool" >/dev/null || die "$tool is missing: run scripts/cloud-setup.sh"
    done
    alive game && die "already running (stop it first)"
    mkdir -p "$dir/save"
    stop_one xvfb
    exe="${PLAYTEST_EXE:-target/debug/leader}"
    [[ -n "${PLAYTEST_EXE:-}" ]] || cargo build -q -p game
    # Xvfb picks a free display and writes its number to fd 3.
    : > "$dir/display"
    Xvfb -displayfd 3 -screen 0 "${size}x24" -nolisten tcp 3> "$dir/display" > "$dir/xvfb.log" 2>&1 &
    echo $! > "$dir/xvfb.pid"
    for _ in $(seq 50); do [[ -s "$dir/display" ]] && break; sleep 0.1; done
    [[ -s "$dir/display" ]] || die "Xvfb didn't start: $(cat "$dir/xvfb.log")"
    DISPLAY=":$(cat "$dir/display")"
    export DISPLAY
    LEADER_SAVE_DIR="$(realpath "$dir/save")" "$exe" --size "$size" "$@" > "$dir/game.log" 2>&1 3>&- &
    echo $! > "$dir/game.pid"
    win=""
    for _ in $(seq 100); do
      win="$(xdotool search --onlyvisible --name . 2>/dev/null | tail -n 1 || true)"
      [[ -n "$win" ]] && break
      alive game || break
      sleep 0.1
    done
    [[ -n "$win" ]] || { cat "$dir/game.log" >&2; stop_one game; stop_one xvfb; die "no game window"; }
    # There is no window manager: place and focus the window ourselves.
    xdotool windowmove "$win" 0 0 windowfocus "$win"
    sleep 1
    shot start
    ;;
  click) [[ $# -ge 2 ]] || die "click X Y [NAME]"
    need_game
    # Settle on the spot first: egui needs a frame to see the hover.
    xdotool mousemove "$1" "$2"; sleep 0.15
    xdotool mousedown 1; sleep 0.08; xdotool mouseup 1
    shot "${3:-}" ;;
  move) [[ $# -ge 2 ]] || die "move X Y [NAME]"
    need_game; xdotool mousemove "$1" "$2"; shot "${3:-}" ;;
  key) [[ $# -ge 1 ]] || die "key KEY [NAME]"
    need_game; xdotool key --delay 80 "$1"; shot "${2:-}" ;;
  type) [[ $# -ge 1 ]] || die "type TEXT [NAME]"
    need_game; xdotool type --delay 40 -- "$1"; shot "${2:-}" ;;
  scroll) case "${1:-}" in up) b=4 ;; down) b=5 ;; *) die "scroll up|down [NAME]" ;; esac
    need_game; xdotool click --repeat 5 --delay 40 "$b"; shot "${2:-}" ;;
  shot) need_game; shot "${1:-}" ;;
  status) if alive game; then echo "running on :$(cat "$dir/display")"; else echo "not running"; fi
    grep -E "panicked|^Error:" "$dir/game.log" 2>/dev/null || true ;;
  stop) stop_one game; stop_one xvfb; echo "stopped" ;;
  *) sed -n '2,/^set -euo/p' "$0" | sed '$d; s/^# \{0,1\}//' ;;
esac
