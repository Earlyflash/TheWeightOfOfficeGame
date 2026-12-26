# Voiced narration

A voice can read the paper on the desk, and what came of your decision (#76).
The game plays clips that you make on your own machine. No voice actors, no
paid or online service, and no clips in the repository: without them the game
is simply silent.

## Making the clips

```sh
scripts/gen-voice.sh                       # every line that is new or was edited
scripts/gen-voice.sh --only selm_memorial  # one dilemma
scripts/gen-voice.sh --force               # all of them again
```

The first run downloads the engine and the voice (63 MB, checked against a
known checksum) into `target/voice/`. After that it works offline. It needs
`python3` with `venv`. Then start the game: Options, Audio, Voice sets the
volume, and "Mute all" silences it with everything else.

## How it works

- `polsim voice-lines` lists every line as JSON: a dilemma's text
  (`briefing`), the paragraphs earlier decisions add (`memory-N`), the words
  for a paper you slept on (`returning`) and each option's outcome
  (`option-N`).
- The script writes `audio/voice/<dilemma>/<line>.ogg`, with the words it
  speaks beside it in a `.txt`. `audio/voice/` is ignored by git.
- `crates/game/src/voice.rs` looks for `audio/voice/` next to `content/` and
  plays a clip only when its words are on the screen. After a text edit the
  old clip stays silent until you run the script again.
- Music drops while the voice reads. The voice waits behind the pause menu
  and stops when you move on.
- Not read: headlines, ministers' advice, newspapers, and sentences the game
  puts together as you play, such as what your political capital bought.
- `scripts/package.sh` copies the clips into a release folder if they are
  there. Releases built by CI have none.

## Why Piper

| | Cost | Quality | Verdict |
|---|---|---|---|
| **[Piper](https://github.com/OHF-Voice/piper1-gpl), clips made ahead of time** | Free. All 769 lines took 7 minutes on 4 CPU cores and come to 100 minutes of speech, 33 MB | Natural, the same on every player's machine | **Chosen** |
| The operating system's own voice, live | Free, no files | Differs per machine; often no voice at all on Linux; robotic at worst | A fallback to consider for players who use screen readers |
| Recorded actors | High, and again with every text edit | Best | Ruled out |

**Licences.** Piper is GPL-3.0. We only run it as a tool: neither its code nor
its model is part of the game, so the game's own licence isn't affected. Voices
have their own licences, and many can't be used in a game that is sold.
We use `en_GB-cori-medium`, a British voice under
[CC BY 4.0](https://creativecommons.org/licenses/by/4.0/), which allows
commercial use with credit. The credit is in `content/credits.toml`; keep it
there. By contrast `en_GB-alan-medium`, the obvious first pick, is marked "Not
licensed for commercial use". Read a voice's `MODEL_CARD` before switching.

To switch, change `MODEL`, `MODEL_URL` and the two checksums in
`scripts/gen-voice.sh`, run it with `--force`, and update the credit.
