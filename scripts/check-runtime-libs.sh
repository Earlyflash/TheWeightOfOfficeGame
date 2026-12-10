#!/usr/bin/env bash
# Check that a packaged game finds every library it needs on a clean machine
# (#288). GitHub's runners ship developer libraries a tester's PC may lack, so
# .github/workflows/clean-machine.yml runs this, then scripts/smoke-test.sh,
# in stock containers that hold only scripts/install-runtime.sh's packages.
#
# Linux binary (`leader`):
#   1. `ldd`: every library it links must resolve (ALSA, libudev, ...).
#   2. The libraries the game opens at runtime with dlopen must be present:
#      X11 and xkbcommon for the window, and Vulkan or EGL/OpenGL for drawing.
#      ldd never lists these, so they are named below.
# Windows binary (`leader.exe`, read on Linux with objdump): list the DLLs it
# imports and fail on any a stock Windows 10/11 lacks (the Visual C++ runtime,
# MinGW runtimes, old DirectX redistributables).
# Every failure is a line "missing library: <name>".
#
# Usage: scripts/check-runtime-libs.sh <leader | leader.exe> [--expect-missing LIB]
#   --expect-missing  canary: exit 0 only if the check FAILS naming LIB. CI
#                     deletes LIB first, so the check can't silently go blind.
set -euo pipefail

exe="" expect=""
while [[ $# -gt 0 ]]; do
  case "$1" in
    --expect-missing) expect="$2"; shift 2 ;;
    -h|--help) sed -n '2,19p' "$0"; exit 0 ;;
    -*) echo "unknown argument: $1" >&2; exit 2 ;;
    *) exe="$1"; shift ;;
  esac
done
[[ -n "$exe" && -f "$exe" ]] || { echo "::error::usage: scripts/check-runtime-libs.sh <leader | leader.exe>"; exit 2; }

# Libraries the Linux build dlopens (winit, xkbcommon-dl, wgpu/glutin), by
# soname. "a|b|c" means any one of them will do.
runtime_libs=(
  "libX11.so.6" "libX11-xcb.so.1" "libXcursor.so.1" "libXrandr.so.2" "libXi.so.6"
  "libxkbcommon.so.0" "libxkbcommon-x11.so.0"
  "libvulkan.so.1|libEGL.so.1|libGL.so.1"
)
# DLLs the Windows build may not import, because a stock Windows lacks them.
not_on_windows='^(vcruntime[0-9_]*|msvcp[0-9_]*|msvcr[0-9]*|concrt[0-9]*|vcomp[0-9]*|ucrtbased|libgcc_s_[a-z0-9_-]*|libstdc\+\+-[0-9]+|libwinpthread-[0-9]+|xinput1_3|d3dx[0-9_]*|xaudio2_7|x3daudio1_7|openal32)\.dll$'

problems=()
missing() { echo "missing library: $1"; problems+=("$1"); }

# A soname is present if a file for it exists where the loader looks: the
# ld.so cache (checked file by file, because a deleted library stays in the
# cache) or the usual library folders.
has_lib() {
  local name path d
  for name in ${1//|/ }; do
    while read -r path; do
      [[ -e "$path" ]] && return 0
    done < <(ldconfig -p 2>/dev/null | awk -v n="$name" '$1 == n { print $NF }')
    for d in /lib64 /usr/lib64 /lib/x86_64-linux-gnu /usr/lib/x86_64-linux-gnu /usr/lib; do
      [[ -e "$d/$name" ]] && return 0
    done
  done
  return 1
}

case "$exe" in
  *.exe)
    command -v objdump >/dev/null || { echo "::error::objdump (binutils) is needed to read a Windows binary's imports"; exit 2; }
    dlls="$(objdump -p "$exe" | sed -n 's/^[[:space:]]*DLL Name: //p' | tr 'A-Z' 'a-z' | sort -u)"
    [[ -n "$dlls" ]] || { echo "::error::no DLL imports found in $exe (not a Windows binary?)"; exit 2; }
    echo "imports: $(tr '\n' ' ' <<<"$dlls")"
    while IFS= read -r dll; do
      if grep -Eq "$not_on_windows" <<<"$dll"; then missing "$dll (not part of a stock Windows)"; fi
    done <<<"$dlls"
    ;;
  *)
    while IFS= read -r line; do
      if [[ "$line" == *"not found"* ]]; then missing "$(awk '{print $1}' <<<"$line")"; fi
    done < <(ldd "$exe" 2>&1)
    for lib in "${runtime_libs[@]}"; do
      has_lib "$lib" || missing "$lib"
    done
    ;;
esac

if [[ -n "$expect" ]]; then
  for p in "${problems[@]}"; do
    if [[ "$p" == *"$expect"* ]]; then echo "canary ok: the check failed and named $expect"; exit 0; fi
  done
  echo "::error::canary: $expect was removed but the check did not name it (found: ${problems[*]:-nothing})"
  exit 1
fi
if [[ ${#problems[@]} -gt 0 ]]; then
  echo "::error::$(basename "$exe") needs libraries this machine lacks: ${problems[*]}"
  exit 1
fi
echo "every library $(basename "$exe") needs is here"
