#!/usr/bin/env bash
# Make the narration clips on this machine: audio/voice/<dilemma>/<line>.ogg,
# each with the words it speaks beside it in a .txt (docs/VOICE.md).
#
#   scripts/gen-voice.sh                  every line that is new or was edited
#   scripts/gen-voice.sh --only ID        one dilemma (repeat for more)
#   scripts/gen-voice.sh --force          make them all again
#   scripts/gen-voice.sh --check          only check that every line has one
#
# Everything runs offline once the voice (63 MB) and Piper have been
# downloaded into target/voice/. The clips are build output: never committed.
# Needs python3 with venv.
set -euo pipefail
cd "$(dirname "$0")/.."

MODEL=en_GB-cori-medium
MODEL_URL=https://huggingface.co/rhasspy/piper-voices/resolve/main/en/en_GB/cori/medium
ONNX_SHA=2e0a55e140de672aa19b182602b407607bd2e6c35fc6020c0b1516053c02e995
JSON_SHA=7204f5ead17759278419129290e51ebb414f09f7ac6cd0e567532592956bbbac
PACKAGES=(piper-tts==1.9.2 soundfile==0.14.0)
WORK=target/voice

for a in "$@"; do
  if [[ "$a" == -h || "$a" == --help ]]; then sed -n '2,13s/^# \{0,1\}//p' "$0"; exit 0; fi
done

mkdir -p "$WORK"
cargo run --quiet -p polsim -- voice-lines > "$WORK/lines.json"
if [[ " $* " == *" --check "* ]]; then # needs neither Piper nor the voice
  exec python3 scripts/gen-voice.py "$WORK/lines.json" "$WORK/$MODEL.onnx" audio/voice "$@"
fi

PY="$WORK/venv/bin/python"
[[ -x "$PY" ]] || PY="$WORK/venv/Scripts/python.exe" # Windows (Git Bash)
if [[ "$(cat "$WORK/packages" 2>/dev/null)" != "${PACKAGES[*]}" ]]; then
  echo "installing Piper into $WORK/venv"
  python3 -m venv "$WORK/venv"
  PY="$WORK/venv/bin/python"; [[ -x "$PY" ]] || PY="$WORK/venv/Scripts/python.exe"
  "$PY" -m pip install --quiet --disable-pip-version-check "${PACKAGES[@]}"
  echo "${PACKAGES[*]}" > "$WORK/packages"
fi

# A download that stops short, or isn't the voice this was tested with,
# never replaces a good one.
fetch() { # file sha256
  if echo "$2  $WORK/$1" | sha256sum --check --status 2>/dev/null; then return; fi
  echo "downloading $1"
  curl --fail --location --silent --show-error -o "$WORK/$1.part" "$MODEL_URL/$1"
  if ! echo "$2  $WORK/$1.part" | sha256sum --check --status; then
    echo "$1: checksum mismatch, not using it" >&2
    exit 1
  fi
  mv "$WORK/$1.part" "$WORK/$1"
}
fetch "$MODEL.onnx" "$ONNX_SHA"
fetch "$MODEL.onnx.json" "$JSON_SHA"

"$PY" scripts/gen-voice.py "$WORK/lines.json" "$WORK/$MODEL.onnx" audio/voice "$@"
