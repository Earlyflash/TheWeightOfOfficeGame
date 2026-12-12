#!/usr/bin/env bash
# Install only what a tester's Linux desktop already has for the game to run
# (#288): X11 and xkbcommon, OpenGL/Vulkan drivers (Mesa), ALSA and libudev.
# No -dev packages, no compilers. Unless --no-xvfb, it also adds what the test
# itself needs and a desktop already has: a virtual display (xvfb), tar and
# ldd. .github/workflows/clean-machine.yml runs this in stock Ubuntu, Debian
# and Fedora containers, so this list IS the game's runtime requirements as
# docs/TESTERS.md documents them; keep the two in step.
# Usage, as root, in a container only: scripts/install-runtime.sh [--no-xvfb]
set -euo pipefail
xvfb=1
[[ "${1:-}" == "--no-xvfb" ]] && xvfb=0
. /etc/os-release
case " $ID ${ID_LIKE:-} " in
  *" debian "*|*" ubuntu "*)
    export DEBIAN_FRONTEND=noninteractive
    apt-get update -qq
    pkgs=(libx11-6 libx11-xcb1 libxcursor1 libxrandr2 libxi6 libxkbcommon0 libxkbcommon-x11-0
          libgl1 libegl1 libgl1-mesa-dri libvulkan1 mesa-vulkan-drivers libudev1)
    # Ubuntu 24.04 renamed ALSA's library package for the 64-bit time_t move.
    if apt-cache show libasound2t64 >/dev/null 2>&1; then pkgs+=(libasound2t64); else pkgs+=(libasound2); fi
    [[ $xvfb == 1 ]] && pkgs+=(xvfb xauth tar gzip procps)
    apt-get install -y -qq --no-install-recommends "${pkgs[@]}" >/dev/null ;;
  *" fedora "*|*" rhel "*)
    pkgs=(libX11 libX11-xcb libXcursor libXrandr libXi libxkbcommon libxkbcommon-x11
          mesa-libGL mesa-libEGL mesa-dri-drivers mesa-vulkan-drivers vulkan-loader alsa-lib systemd-libs)
    [[ $xvfb == 1 ]] && pkgs+=(xorg-x11-server-Xvfb xorg-x11-xauth util-linux tar gzip findutils procps-ng /usr/bin/ldd)
    dnf install -y -q --setopt=install_weak_deps=False "${pkgs[@]}" >/dev/null ;;
  *) echo "unsupported distro: $ID" >&2; exit 2 ;;
esac
echo "runtime libraries installed on $PRETTY_NAME"
