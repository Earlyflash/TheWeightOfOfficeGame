# What we collect

The Weight of Office can share how you play and send crash reports, but
only if you say yes. The first time you start the game it asks you two
questions, and nothing is collected until you have answered both:

- **Share how I play?** The choices you make and how your games end.
- **Send crash reports?** What went wrong when the game crashes, and the
  game you were playing up to then.

You can say yes to one, both or neither. You can change your answers at any
time in **Options → Privacy**.

This page lists everything the game can send, so you can see exactly what
you are agreeing to. It is built into the game, so the copy you read in the
game always matches the version you are playing.

## Who collects it, and why

The game's developer collects it, to:

- balance the game and improve its dilemmas, by seeing which choices people
  make and where games end;
- fix crashes.

It is never sold and never used for advertising. Nothing about one player or
one game is ever shared with anyone else.

## On the game's website

If you share how you play, your games count towards **totals across all
players** on the game's website: how many games were played, how they end,
how long a career lasts, and the most and least popular choices in some
well-known dilemmas.

- Only totals appear, never anything about one player or one game.
- A figure drawn from fewer than 10 games, or from fewer than 3 players, is
  left out.
- Only games started on a version of the game with this notice count, and
  only if you said yes to sharing. If you said yes before totals went on the
  website, the game asks you again, and shares nothing until you answer.
- Crash reports are never part of it.
- The totals change only when at least 10 games have been added or removed,
  so no change shows one game. If you delete your data, your games drop out
  then.

## If you choose "Share how I play"

The game sends a few small events and, when a game ends, a record of that
game. Every event carries:

| Item | What it is | Example | Why |
|---|---|---|---|
| `install_id` | A random ID made by the game on your computer | `0b6e4f1c-6a8e-…` | To tell one player's games apart from another's |
| `seq` | A counting number for each event | `1765152000001` | So an event sent twice is only stored once |
| `type` | Which event it is (see below) | `game_over` | |
| `date` | The day, in UTC. Never the time | `2026-12-08` | To see changes between versions over time |
| `game_version` | The version of the game | `v0.0.4 (26a8736)` | To compare versions |
| `game_id` | A random ID for one game (game events only) | `6f1d2c3b-…` | To link a game's events and its record |

### Events

**`session_start`**: when you start playing, with the settings you play
with.

| Item | What it is | Example | Why |
|---|---|---|---|
| `os` | Windows, Linux or macOS | `linux` | To know which systems to test on |
| `screen` | Your screen size, rounded into a band | `1920-2559` | To make sure everything fits |
| `ui_scale` | Text and UI size, in percent | `100` | The same |
| `palette` | The colour palette | `colourblind` | To see which accessibility options are used |
| `reduced_motion` | Reduced motion on or off | `false` | The same |
| `dyslexic_font` | The dyslexia-friendly font on or off | `false` | The same |
| `hidden_stats` | Hidden stats on or off | `true` | To balance both ways of playing |
| `briefed` | "Ministers brief the numbers" on or off | `false` | The same |
| `timers` | Countdown timers on or off | `true` | The same |
| `gamepad` | Whether a gamepad is connected | `false` | To see how many play with one |

**`session_end`**: when you close the game.

| Item | What it is | Example | Why |
|---|---|---|---|
| `minutes` | Minutes played this session | `42` | To see how long sessions last |
| `decisions` | Decisions made this session | `18` | The same |

**`game_start`**: when you start a new game.

| Item | What it is | Example | Why |
|---|---|---|---|
| `scenario` | The starting scenario you picked | `after_the_crash` | To see which starts people choose |
| `seed` | The number the game's events were drawn from | `"8312…"` | So the game can be replayed exactly (see below) |

**`election`**: after each general election.

| Item | What it is | Example | Why |
|---|---|---|---|
| `turn` | The turn of the election | `16` | To balance elections |
| `result` | `won`, `lost` or `hung` | `won` | The same |
| `seats` | Your party's seats | `81` | The same |

**`game_over`**: when a game ends.

| Item | What it is | Example | Why |
|---|---|---|---|
| `cause` | Why it ended | `lost_election:term2` | To see where games end |
| `turn` | The turn it ended on | `31` | The same |
| `elections_won` | Elections you won in it | `1` | The same |

### Files

When a game ends, and when you close the game in the middle of one, two
files describe that game. A later copy for the same game replaces the
earlier one.

| File | What it contains | Why |
|---|---|---|
| `replay` | The game's seed, the content version, the starting scenario, the wins that unlocked extras (`unlocks`) and every choice you made (options, political capital spent, whose account you believed or asked for in writing, polls, cabinet votes, answers at question time, press moves, reshuffles and so on). Nothing else: no names, no text you typed, no settings | The game always plays out the same way from the same seed and choices, so we can rebuild your whole game from it and see every turn |
| `replay` (`inheritance`) | Only if you took the country over from an earlier game: how that game ended, its final figures and which of its laws still stand | Your game starts from that country, so we need it to rebuild the game |
| `replay` (`background`) | Only if you picked one: which of the game's backgrounds your leader has, for example `doctor` | It changes how your game starts, so we need it to rebuild the game |
| `timing` | The seconds you spent on each of those choices, for example `[12.5, 40, 3]`. The clock pauses while the game is in the background or paused, and stops at 15 minutes | To see which dilemmas are hard to decide |

If a game leaves out subjects you chose to skip (Options, Access), neither
file is sent for it, not even with a crash report. Which subjects you skip is
never sent. Nothing at all is sent about a game with player packs in it, not
even a crash report, nor which packs you have.

## If you choose "Send crash reports"

If the game crashes, the next time you start it, it sends one crash
report. Each crash is reported once. It goes even if you don't share how
you play, because we need the game's choices to make the crash happen
again and fix it.

**`crash`**: one event per crash.

| Item | What it is | Example | Why |
|---|---|---|---|
| `turn` | The turn the game was on, or nothing if no game was in play | `12` | To find the moment it crashed |
| `panic` | The first line of the error, at most 200 characters, cleaned as below | `index out of bounds: the len is 3 but the index is 3` | To tell one crash from another |

It also says which version of the game crashed, as every upload does, and
names the game's ID if a game was in play.

**Files** sent with it:

| File | What it contains | Why |
|---|---|---|
| `crash_log` | The crash log the game saved: the game's version, your operating system (for example `linux x86_64`), the game's seed and turn, the error, and where in the game's code it happened (a list of the game's functions, called a backtrace). The time of day is taken out | To see what went wrong and where |
| `replay` | The game you were playing, up to the crash, exactly as described under "Share how I play" above | To make the crash happen again |

**Cleaned before it is sent:** your home folder (for example
`/home/yourname` or `C:\Users\yourname`) and your user name are replaced with
`~` everywhere in the log and the error. Nothing else from your computer
is in it.

## What we never collect

- your name, any account, or your email address;
- your IP address. The server uses it for a moment to stop floods of
  requests, and never stores or logs it;
- hardware IDs, serial numbers or anything that identifies your computer;
- file paths on your computer (a crash log names only the game's own code
  files), other software on your computer, or the time of day (dates
  only);
- anything you type;
- the times the game keeps for "Which one was hardest for you?", your answer
  and the cards you make from it. They stay on your computer.

## Your IDs

Your **install ID** is a random number made by the game. It is not based on
your computer, your account or anything about you, so it can't be linked to
you. The game also makes a random **install secret**, which only your copy
of the game knows. It is sent with uploads so that only you can add to or
delete your data. The server keeps only a scrambled form of it (a hash).

Both are kept in the game's settings file. **Options → Privacy → Reset my
ID** gives you new ones, and anything sent afterwards can't be connected
with what was sent before.

## Where it's kept, and for how long

Everything is stored with Cloudflare, in Western Europe, and deleted after
18 months.

## Your controls

In **Options → Privacy** you can:

- change either answer at any time. Turning one off also deletes anything of
  that kind still waiting to be sent;
- see **What's sent**: everything waiting to be sent, exactly as it will
  be sent;
- **Reset my ID**;
- **Delete my data**, which removes everything sent from this copy of the
  game from the server, then gives you a new ID.

The game sends only when it is a released version. Versions you build
yourself never send anything.

## Questions

For questions or a deletion request, open an issue on the game's GitHub
page using the **Privacy question** form. There will be an email address
here before the game is on Steam.
