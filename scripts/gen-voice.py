"""Speak the lines `polsim voice-lines` prints. Run by scripts/gen-voice.sh."""

import argparse
import json
import sys
from pathlib import Path

# Vorbis from 0 (best, biggest) to 1. Plenty for one voice at 22 kHz.
COMPRESSION = 0.8


def speak(voice, text, ogg):
    """Write `text` to `ogg`; returns how many seconds it lasts."""
    import numpy as np
    import soundfile

    chunks = list(voice.synthesize(text))
    rate = chunks[0].sample_rate
    samples = np.concatenate([c.audio_float_array for c in chunks])
    ogg.parent.mkdir(parents=True, exist_ok=True)
    # The words are written last, so a clip cut short is never used.
    words = ogg.with_suffix(".txt")
    words.unlink(missing_ok=True)
    soundfile.write(
        ogg, samples, rate, format="OGG", subtype="VORBIS", compression_level=COMPRESSION
    )
    words.write_text(text, encoding="utf-8")
    return len(samples) / rate


def current(ogg, text):
    words = ogg.with_suffix(".txt")
    return ogg.is_file() and words.is_file() and words.read_text(encoding="utf-8") == text


def remove_unused(out, wanted):
    """Delete clips for lines the game no longer has, so they don't ship."""
    unused = [
        p
        for p in sorted(out.glob("*/*"))
        if p.suffix in (".ogg", ".txt")
        and p.relative_to(out).with_suffix("").as_posix() not in wanted
    ]
    for p in unused:
        p.unlink()
        if not any(p.parent.iterdir()):
            p.parent.rmdir()
    if unused:
        print(f"removed {len({p.with_suffix('') for p in unused})} clips no line uses")


def main():
    ap = argparse.ArgumentParser(prog="scripts/gen-voice.sh")
    ap.add_argument("lines", type=Path)
    ap.add_argument("model", type=Path)
    ap.add_argument("out", type=Path)
    ap.add_argument("--only", action="append", metavar="ID", help="just this dilemma")
    ap.add_argument("--force", action="store_true", help="make every clip again")
    ap.add_argument("--check", action="store_true", help="make nothing; fail if a clip is missing")
    args = ap.parse_args()

    lines = json.loads(args.lines.read_text(encoding="utf-8"))
    wanted = {line["file"]: line["text"] for line in lines}
    if args.only:
        known = {f.split("/")[0] for f in wanted}
        if missing := sorted(set(args.only) - known):
            sys.exit(f"no such dilemma: {', '.join(missing)}")
        wanted = {f: t for f, t in wanted.items() if f.split("/")[0] in args.only}

    if not args.only and not args.check:
        remove_unused(args.out, wanted)
    todo = [
        (args.out / f"{file}.ogg", text)
        for file, text in wanted.items()
        if args.force or not current(args.out / f"{file}.ogg", text)
    ]
    print(f"{len(wanted)} lines, {len(todo)} to speak")
    if args.check:
        if todo:
            sys.exit(f"no up-to-date clip for {todo[0][0]} and {len(todo) - 1} more")
        return
    if todo:
        from piper_tts import PiperVoice

        voice = PiperVoice.load(args.model)
        seconds = 0.0
        for n, (ogg, text) in enumerate(todo, 1):
            seconds += speak(voice, text, ogg)
            if n % 50 == 0 or n == len(todo):
                print(f"  {n}/{len(todo)}", flush=True)
        size = sum(ogg.stat().st_size for ogg, _ in todo)
        print(f"{seconds / 60:.1f} minutes of speech, {size / 1e6:.1f} MB, in {args.out}")


if __name__ == "__main__":
    main()
