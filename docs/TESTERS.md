# The Weight of Office: tester build

Thanks for testing! This is an early prototype of a political-leader game set
in the fictional Republic of Calder. Each quarter you face a dilemma, your
cabinet argues about it, and you try to keep your coalition together for two
terms.

## Running the game

Keep the `content` folder next to the program. The game reads its dilemmas
and portraits from there and will not start without it.

### Windows (10 or 11, 64-bit)

1. Unzip `the-weight-of-office-<version>-windows-x86_64.zip` somewhere you can
   write to, such as your Desktop. Don't run it from inside the zip.
2. Double-click `leader.exe`.
3. **"Windows protected your PC" (SmartScreen).** The tester builds are not
   code-signed yet, so Windows warns about every new version. Click
   **More info**, then **Run anyway**. Some antivirus tools may also quarantine
   an unsigned file; if yours does, please tell us which one.

### Linux (x86_64)

1. Extract the archive:
   `tar xzf the-weight-of-office-<version>-linux-x86_64.tar.gz`
2. Run it: `cd the-weight-of-office-<version>-linux-x86_64 && ./leader`
3. It needs working graphics drivers (Vulkan or OpenGL) and Wayland or X11,
   which a normal desktop install has. If it fails to start with an error
   about `libxkbcommon-x11` or `CreateSurfaceError`, install the missing
   libraries (Debian/Ubuntu:
   `sudo apt install libxkbcommon-x11-0 libvulkan1 mesa-vulkan-drivers libgl1`)
   and include the terminal output in your bug report.

macOS is not supported yet.

## Saves

The game autosaves after every decision; **Continue** on the title screen
resumes. Saves live in:

- Windows: `%APPDATA%\the-weight-of-office\`
- Linux: `~/.local/share/the-weight-of-office/`

When a game ends, the same folder gets `last-game.replay.json`: a replay
that rebuilds that whole game exactly.

Delete that folder to start completely fresh. A new version may not be able
to read an older save.

## Sharing how you play

The first time you start the game it asks two questions: **Share how I
play?** and **Send crash reports?** Nothing is pre-selected, and nothing is
collected until you answer. Saying yes to the first sends the choices you
make and how your games end, which helps balance the dilemmas far more than
our test bots can. "Exactly what we collect" on that card lists every field
(it's `docs/PRIVACY.md`). You can change your answers, see what's waiting to
be sent, or delete everything you sent, in **Options → Privacy**. The queue
of items waiting to be sent is `telemetry-queue.jsonl` in the save folder.

## Reporting bugs and feedback

Open an issue at
<https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/new/choose> (you need a
free GitHub account). Pick **Bug report** for something broken, or
**Feedback** for anything else: a dilemma that felt one-sided, a choice that
seemed obviously right, confusing text, balance.

Please include:

- the version (it is in the archive name, e.g. `v0.1.0`) and your OS;
- what you did, what you expected, and what happened;
- a screenshot if it's visual, your save file (`autosave.json`) if the bug
  is about a game in progress, or `last-game.replay.json` if the game had
  ended;
- on Linux, any text the terminal printed.

If you can't use GitHub, send the same details to whoever gave you the build.
