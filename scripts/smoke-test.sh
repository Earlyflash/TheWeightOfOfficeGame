#!/usr/bin/env bash
# Smoke-test a packaged build the way a tester gets it: unpack the archive
# (or copy the folder) somewhere fresh, check what's inside, then launch the
# real binary twice from another directory:
#   1. automated: --seed 3 --autoplay 2 --screenshot, which must exit 0 and
#      write a real PNG;
#   2. as a player: a plain launch that must still be running after
#      SMOKE_SECONDS (default 20) with no panic and no crash log.
# Saves and settings go to a throwaway LEADER_SAVE_DIR, and the consent card
# is pre-answered "no" so nothing is ever sent from CI.
#
# Usage: scripts/smoke-test.sh <archive.tar.gz | archive.zip | package-dir>
# SMOKE_VOICE=1 also requires the narration clips, as releases do.
# Linux needs a display: run it under `xvfb-run -a`.
set -euo pipefail

src="${1:?usage: scripts/smoke-test.sh <archive or package dir>}"
src="$(cd "$(dirname "$src")" && pwd)/$(basename "$src")"
secs="${SMOKE_SECONDS:-20}"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
fail() { echo "::error::smoke test: $*"; exit 1; }

# Unpack into a fresh folder, so nothing from the checkout can leak in.
mkdir -p "$work/unpacked"
case "$src" in
  *.tar.gz|*.tgz) tar -xzf "$src" -C "$work/unpacked" ;;
  *.zip)
    # Some Windows runners' Git Bash has no unzip (#288): use PowerShell there.
    if command -v unzip >/dev/null; then unzip -q "$src" -d "$work/unpacked"
    else powershell.exe -NoProfile -Command "Expand-Archive -LiteralPath '$(cygpath -w "$src")' -DestinationPath '$(cygpath -w "$work/unpacked")'"
    fi ;;
  *) [[ -d "$src" ]] || fail "$src is not an archive or a folder"
     cp -r "$src" "$work/unpacked/" ;;
esac
pkg="$(find "$work/unpacked" -mindepth 1 -maxdepth 1 -type d | head -n1)"
[[ -n "$pkg" ]] || fail "the archive has no top-level folder"
echo "package: $(basename "$pkg")"

# What the archive must hold.
exe="$pkg/leader"
[[ -f "$pkg/leader.exe" ]] && exe="$pkg/leader.exe"
for f in "$exe" "$pkg/README.md" "$pkg/CHANGELOG.md" "$pkg/content/world.toml"; do
  [[ -f "$f" ]] || fail "missing ${f#"$pkg"/}"
done
for d in dilemmas portraits scenarios; do
  [[ -n "$(ls -A "$pkg/content/$d" 2>/dev/null)" ]] || fail "content/$d is missing or empty"
done
# Releases carry narration (docs/VOICE.md); a package built by hand may not.
if [[ -n "${SMOKE_VOICE:-}" ]]; then
  [[ -d "$pkg/audio/voice" ]] || fail "no narration (audio/voice)"
  clips="$(find "$pkg/audio/voice" -name '*.ogg' -size +0 | wc -l)"
  words="$(find "$pkg/audio/voice" -name '*.txt' -size +0 | wc -l)"
  [[ "$clips" -gt 0 && "$clips" -eq "$words" ]] || fail "audio/voice has $clips clips and $words texts"
  echo "narration: $clips clips"
fi
if [[ "$exe" == */leader ]]; then
  [[ -x "$exe" ]] || fail "leader is not executable"
  # Shared libraries a tester's system must provide.
  if missing="$(ldd "$exe" | grep 'not found')"; then fail "missing libraries: $missing"; fi
fi

# Run from somewhere else, as a double-click or a shortcut would.
mkdir -p "$work/cwd" "$work/save"
cd "$work/cwd"
export LEADER_SAVE_DIR="$work/save" RUST_BACKTRACE=1
panicked() { grep -E "panicked|FATAL|Error:" "$1" >/dev/null; }

echo "1/2 autoplay with a screenshot"
code=0
timeout 180 "$exe" --seed 3 --autoplay 2 --screenshot "$work/shot.png" > "$work/auto.log" 2>&1 || code=$?
cat "$work/auto.log"
[[ "$code" -eq 0 ]] || fail "autoplay run exited with $code"
panicked "$work/auto.log" && fail "autoplay run reported an error"
size="$(wc -c < "$work/shot.png" 2>/dev/null || echo 0)"
[[ "$size" -gt 20000 ]] || fail "screenshot missing or blank ($size bytes)"
if [[ -n "${SMOKE_SHOT:-}" ]]; then cp "$work/shot.png" "$SMOKE_SHOT"; fi

echo "2/2 a player's launch, kept open for ${secs}s"
printf 'share_play = false\nsend_crashes = false\n' > "$work/save/settings.toml"
"$exe" > "$work/play.log" 2>&1 &
pid=$!
sleep "$secs"
if ! kill -0 "$pid" 2>/dev/null; then
  code=0; wait "$pid" || code=$?
  cat "$work/play.log"
  fail "the game quit by itself within ${secs}s (exit $code)"
fi
kill "$pid" 2>/dev/null || true
wait "$pid" 2>/dev/null || true
cat "$work/play.log"
panicked "$work/play.log" && fail "the player's launch reported an error"
if ls "$work/save"/crash-*.log >/dev/null 2>&1; then
  cat "$work/save"/crash-*.log
  fail "the game wrote a crash log"
fi
echo "smoke test passed: $(basename "$pkg")"
