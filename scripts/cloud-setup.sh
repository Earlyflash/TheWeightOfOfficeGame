#!/usr/bin/env bash
# Idempotent setup for a fresh Linux cloud/CI environment (e.g. a Claude Code
# cloud session). Safe to run every session: each step skips itself when its
# work is already done, so on a box made by the cloud environment's setup
# script (scripts/cloud-env-setup.sh) it takes seconds.
set -euo pipefail
cd "$(dirname "$0")/.."
SUDO=""; [[ $(id -u) -ne 0 ]] && SUDO="sudo"

if ! command -v cargo >/dev/null; then
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal
  # shellcheck disable=SC1091
  source "$HOME/.cargo/env"
fi
rustup component add rustfmt clippy

# GUI build deps + a virtual display / software renderer for --screenshot.
PKGS=(libxkbcommon-dev libxkbcommon-x11-0 libwayland-dev libx11-dev libxcursor-dev
  libxrandr-dev libxi-dev libgl1-mesa-dev libudev-dev libasound2-dev xvfb xdotool imagemagick mesa-vulkan-drivers libvulkan1)
if command -v apt-get >/dev/null && ! dpkg -s "${PKGS[@]}" >/dev/null 2>&1; then
  # The docker.com apt source in cloud boxes can hang `apt-get update` for 20+
  # minutes; nothing here needs it.
  for f in /etc/apt/sources.list.d/docker*; do
    [[ -e $f ]] && $SUDO mv "$f" "/tmp/$(basename "$f").disabled"
  done
  $SUDO apt-get update -qq
  $SUDO apt-get install -y -qq "${PKGS[@]}" >/dev/null
fi

# A prebuilt target dir left by the environment's setup script: use it, so only
# the workspace crates recompile. CLOUD_TARGET_DIR overrides the location.
# Move it into the repo rather than symlink it: a ./target that resolves outside
# the session's working directories makes every command that reads it (e.g.
# copying target/ui-walk/*.png) stop on a permission prompt, which stalls
# unattended overnight runs. On the same filesystem the move is instant.
CACHE="${CLOUD_TARGET_DIR:-/opt/cargo-target}"
if [[ -L target ]]; then
  src=$(readlink -f target); rm target
  if [[ -d $src ]]; then mv "$src" target && mkdir -p "$src"; fi
fi
if [[ -d $CACHE && ! -e target ]]; then mv "$CACHE" target && mkdir -p "$CACHE"; fi

# Compile everything scripts/check.sh needs, so the gate itself only runs.
cargo build --workspace
cargo clippy --workspace --all-targets --quiet -- -D warnings || echo "clippy: see ./scripts/check.sh"
cargo test --workspace --no-run --quiet || echo "tests don't build: see ./scripts/check.sh"
cargo build --profile gate -p polsim --quiet

# Ideas are GitHub issues (ideas/README.md). scripts/auto/* need a logged-in
# GitHub CLI; cloud agents without one use the GitHub MCP tools instead.
if command -v gh >/dev/null && gh auth status >/dev/null 2>&1; then
  echo "gh: logged in; scripts/auto/next-idea.sh --all prints the idea queue"
else
  echo "gh: not logged in; read idea issues with the GitHub API (label: idea)"
fi
echo "ready: run ./scripts/check.sh"
