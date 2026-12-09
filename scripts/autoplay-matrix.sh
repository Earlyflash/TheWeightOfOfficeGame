#!/usr/bin/env bash
# Play whole games on the real (packaged) game binary, across seeds and every
# starting scenario (each scenario carries its difficulty), to the game-over
# card (#284). The sim's balance run plays thousands of games, but only this
# goes through the GUI binary testers download, its content folder and art.
#
# Each game is `leader --seed S --scenario X --autoplay N --form-default
# --expect-over --screenshot`. A game FAILS on:
#   - a panic, or any non-zero exit (a crash log is kept if one was written);
#   - not reaching game over within N decisions (a stuck screen: exit 3);
#   - a hang past --timeout seconds;
#   - a missing or broken asset, an unknown scenario or argument in the log.
# Passing games are deleted; a failing one keeps its folder under --out with
# log.txt, the save or last-game.replay.json, any crash log, the screenshot
# and repro.sh, the exact command (autoplay is deterministic, so it replays
# the failure).
#
# Usage: scripts/autoplay-matrix.sh [--exe PATH] [--seeds "1 2 3"]
#          [--scenarios "id id"] [--decisions N] [--timeout S] [--out DIR]
#          [--extra "ARGS"] [--expect-fail REGEX]
#   --exe        the game binary (default dist/<os>/leader, else target/release/leader)
#   --seeds      seeds to play (default "1 2 3 4 5")
#   --scenarios  scenario ids (default: every content/scenarios/*.toml next to the binary)
#   --extra      more arguments for every game (e.g. "--crash" to inject a panic)
#   --expect-fail  invert the result: exit 0 only if every game failed with a
#                log line matching REGEX (CI's canary: --extra --crash --expect-fail panicked)
# Linux needs a display: run it under `xvfb-run -a`, or it wraps each game in one.
set -euo pipefail
cd "$(dirname "$0")/.."

exe="" seeds="1 2 3 4 5" scenarios="" decisions=400 limit=180 out="" extra="" expect_fail=""
while [[ $# -gt 0 ]]; do
  case "$1" in
    --exe) exe="$2"; shift 2 ;;
    --seeds) seeds="$2"; shift 2 ;;
    --scenarios) scenarios="$2"; shift 2 ;;
    --decisions) decisions="$2"; shift 2 ;;
    --timeout) limit="$2"; shift 2 ;;
    --out) out="$2"; shift 2 ;;
    --extra) extra="$2"; shift 2 ;;
    --expect-fail) expect_fail="$2"; shift 2 ;;
    -h|--help) sed -n '2,26p' "$0"; exit 0 ;;
    *) echo "unknown argument: $1" >&2; exit 2 ;;
  esac
done

if [[ -z "$exe" ]]; then
  for c in dist/linux/leader dist/windows/leader.exe target/release/leader target/release/leader.exe; do
    [[ -f "$c" ]] && { exe="$c"; break; }
  done
fi
[[ -n "$exe" && -f "$exe" ]] || { echo "::error::no game binary (build with scripts/package.sh or pass --exe)"; exit 2; }
exe="$(cd "$(dirname "$exe")" && pwd)/$(basename "$exe")"
out="${out:-$(mktemp -d)}"
mkdir -p "$out"
out="$(cd "$out" && pwd)"

# The scenarios the binary will load: its own content folder if packaged.
# A bare target/ binary gets the checkout's content, which a package carries.
content="$(dirname "$exe")/content"
if [[ ! -d "$content/scenarios" ]]; then
  content="$PWD/content"
  export LEADER_CONTENT="$content"
fi
if [[ -z "$scenarios" ]]; then
  scenarios="$(sed -n 's/^id *= *"\(.*\)"/\1/p' "$content"/scenarios/*.toml | tr '\n' ' ')"
fi
[[ -n "${scenarios// }" ]] || { echo "::error::no scenarios found in $content/scenarios"; exit 2; }

wrap=()
if [[ "$(uname -s)" == Linux* && -z "${DISPLAY:-}" ]] && command -v xvfb-run >/dev/null; then
  wrap=(xvfb-run -a -s "-screen 0 1280x800x24")
fi

# Log lines that mean something testers would see is broken.
bad='panicked|^art |^embedded art |ignoring unknown argument|no such scenario|Could not find the content|screenshot failed|could not write a crash log'

pass=0 fail=0 failed=() unexpected=0
summary="$out/summary.md"
{ echo "## Autoplay matrix"; echo; echo "| Scenario | Seed | Result |"; echo "|---|---|---|"; } > "$summary"
# Run from a folder outside the checkout, as a tester would.
cwd="$(mktemp -d)"
trap 'rm -rf "$cwd"' EXIT
for sc in $scenarios; do
  for s in $seeds; do
    case_dir="$out/$sc-seed$s"
    rm -rf "$case_dir" && mkdir -p "$case_dir/save"
    # shellcheck disable=SC2206 # --extra is split into words on purpose
    args=(--seed "$s" --scenario "$sc" --autoplay "$decisions" --form-default --expect-over
      --screenshot "$case_dir/over.png" $extra)
    printf 'LEADER_SAVE_DIR=save %q' "$exe" > "$case_dir/repro.sh"
    printf ' %q' "${args[@]}" >> "$case_dir/repro.sh"
    echo >> "$case_dir/repro.sh"
    code=0
    (cd "$cwd" && LEADER_SAVE_DIR="$case_dir/save" RUST_BACKTRACE=1 \
      timeout "$limit" "${wrap[@]}" "$exe" "${args[@]}") > "$case_dir/log.txt" 2>&1 || code=$?
    why=""
    if [[ "$code" -eq 124 ]]; then why="hung for ${limit}s"
    elif [[ "$code" -eq 3 ]]; then why="$(grep -m1 '^autoplay:' "$case_dir/log.txt" || echo 'never reached game over')"
    elif [[ "$code" -ne 0 ]]; then why="exited with $code"
    fi
    if [[ -z "$why" ]] && line="$(grep -m1 -E "$bad" "$case_dir/log.txt")"; then why="log: $line"; fi
    if [[ -z "$why" ]] && ! grep -q '^autoplay: game over' "$case_dir/log.txt"; then why="no game-over line"; fi
    ending="$(sed -n 's/^autoplay: game over at //p' "$case_dir/log.txt" | head -n1)"
    if [[ -z "$why" ]]; then
      pass=$((pass + 1))
      echo "ok   $sc seed $s: $ending"
      echo "| $sc | $s | ok: $ending |" >> "$summary"
      rm -rf "$case_dir"
    else
      fail=$((fail + 1))
      failed+=("$sc seed $s: $why")
      echo "FAIL $sc seed $s: $why"
      echo "| $sc | $s | **FAIL**: ${why//|//} |" >> "$summary"
      tail -n 20 "$case_dir/log.txt" | sed 's/^/     /'
      if [[ -n "$expect_fail" ]] && ! grep -qE "$expect_fail" "$case_dir/log.txt"; then
        unexpected=$((unexpected + 1))
      fi
    fi
  done
done

{ echo; echo "$pass passed, $fail failed. Failing games keep their log, save or replay and repro.sh."; } >> "$summary"
echo "$pass passed, $fail failed (results in $out)"
if [[ -n "$expect_fail" ]]; then
  if [[ "$pass" -eq 0 && "$fail" -gt 0 && "$unexpected" -eq 0 ]]; then
    echo "every game failed with /$expect_fail/, as expected"; exit 0
  fi
  echo "::error::autoplay matrix canary: expected every game to fail with /$expect_fail/; $pass passed, $unexpected failed otherwise"
  exit 1
fi
if [[ "$fail" -gt 0 ]]; then
  for f in "${failed[@]}"; do echo "::error::autoplay matrix: $f"; done
  exit 1
fi
