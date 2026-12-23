#!/bin/bash
# Setup script for the Claude Code cloud environment (paste it into the
# environment's Setup script box). Runs as root in the folder that holds the
# repo checkouts, before Claude starts; the box is then cached as a snapshot
# (if this takes under ~5 minutes), so later sessions start with the apt
# packages installed and every dependency compiled in /opt/cargo-target.
# scripts/cloud-setup.sh moves it into ./target (a symlink out of the
# working dirs makes reads of target/ hit permission prompts). See docs/AUTOMATION.md.
export PATH="/root/.cargo/bin:$PATH"
mv /etc/apt/sources.list.d/docker* /tmp/ 2>/dev/null || true
apt-get update -qq || true
apt-get install -y -qq libxkbcommon-dev libxkbcommon-x11-0 libwayland-dev libx11-dev \
  libxcursor-dev libxrandr-dev libxi-dev libgl1-mesa-dev libudev-dev libasound2-dev xvfb xdotool imagemagick mesa-vulkan-drivers libvulkan1 >/dev/null || true
rustup component add rustfmt clippy || true
mkdir -p /opt/cargo-target
if [ -d TheWeightOfOfficeGame ]; then
  cd TheWeightOfOfficeGame
  [ -e target ] || ln -s /opt/cargo-target target
  cargo build --workspace -q || true
  cargo clippy --workspace --all-targets -q -- -D warnings || true
  cargo test --workspace --no-run -q || true
  cargo build --profile gate -p polsim -q || cargo build --release -p polsim -q || true
fi
exit 0
