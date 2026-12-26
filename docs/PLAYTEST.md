# Playtesting the real game

`scripts/playtest.sh` runs the actual desktop game on a private virtual
display and plays it with real mouse clicks and key presses, taking a
screenshot after each one. It is for an agent (or a person on a headless box)
to play the way a player does and look at what comes up.

It finds what the other checks can't. The UI walk and `--screenshot` open
each screen directly, so they miss anything that depends on how you got
there: a page left open from last time, a section you have to click open, a
hung parliament, a rare paper that is taller than most.

```sh
scripts/playtest.sh start --seed 11      # prints the first screenshot's path
scripts/playtest.sh click 790 373        # X Y, in screenshot pixels
scripts/playtest.sh key Return           # any xdotool key name: 1, Escape, space
scripts/playtest.sh move 60 120          # hover, for tips
scripts/playtest.sh stop
```

Screenshots, the game's log, its saves and its settings go in
`target/playtest/`. Delete `target/playtest/save` to be a new player again
(privacy questions and first-game guide). `PLAYTEST_SIZE=1920x1080`,
`--font dyslexic` or `--ui-scale 1.5` play in other setups.

## A session

1. Start as a new player with a seed nobody has used lately. Play a whole
   term, the election and on to the end of the game, mostly with the
   keyboard but clicking each kind of button at least once.
2. Go off the path: open every folded section, ring the phone, sleep on a
   paper, sack a minister, leave mid-report, start a second game without
   quitting.
3. Look at every screenshot. Several fit in one picture with
   `montage a.png b.png -tile 2x -geometry 1000x+4+4 out.png`. Check them
   against `docs/UI_CHECKLIST.md`, and also read the words: do they repeat,
   contradict the last screen, name a button that isn't there, or give away
   what happens next?
4. Check each find in the code before calling it a bug. Look for an open
   issue, then fix it or file one (`docs/UI_CHECKLIST.md`, "Filing what you
   find") with the seed and the steps.
5. Where a screen can be opened directly, add it to `scripts/ui-walk.sh` so
   the bug can't come back. If it is reached by seed, add `--report-page` or
   `--expect` (`leader --help`), so the walk fails when new content moves
   the seed; `--find-seed` instead of `--seed` finds another.
