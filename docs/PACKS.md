# Player packs

A pack is a folder of dilemmas that somebody other than us wrote. It can add
dilemmas, street voices and pictures to the game, and nothing else: it can't
change or replace what is already there, and it holds no code.

## Playing with packs

Choose **Player packs** on the title menu, then **Open the packs folder**, and
put the pack's folder in there. It appears on the card with a tick box. Every
pack is off until you tick it, and what is ticked joins the next new game you
start. The folder is `packs/`, beside your saves:

- Windows: `%APPDATA%\the-weight-of-office\packs\`
- Linux: `~/.local/share/the-weight-of-office/packs/`

A game with a pack in it earns no medals or unlocks and has no daily score,
and nothing about it is sent to us. Daily challenges and picked seeds leave
packs out, because they are the same game for everyone.

## Try the example

[`docs/example-pack/`](example-pack/) is a small complete pack: two linked
dilemmas about the last lighthouse keepers, three voices and a picture.

```sh
polsim validate --pack docs/example-pack
polsim --pack docs/example-pack play --seed 7 --reveal
polsim --pack docs/example-pack list
```

To write your own, copy that folder, give it a new `id` and change the words.

## What is in a pack

```
harbour_tales/
  pack.toml               who made it (required)
  dilemmas/*.toml         dilemmas, as many files as you like
  voices.toml             what people in the street say (optional)
  events/*.png            pictures, exactly 48 by 32 pixels (optional)
```

```toml
# pack.toml: all four are required
id = "harbour_tales"     # snake_case, up to 32 characters, no double underscore
name = "Harbour Tales"   # up to 40 characters
author = "Your name"     # up to 40 characters
version = "1.0"          # up to 16 characters
```

Dilemmas and voices are written exactly as in the game's own content:
[`CONTENT.md`](CONTENT.md) has every field. Other files, such as a readme, are
ignored.

## Names and flags

Write short names. The game puts your pack's id in front of the ids and flags
you define, so `last_keepers` becomes `harbour_tales__last_keepers`, and two
packs that both have a `last_keepers` don't get in each other's way.

- **Your own flags** work as usual: set one in an option, read it in a later
  dilemma.
- **The main game's flags** can be read, so your dilemma can remember what the
  player did elsewhere: `requires = { flags = ["blanket_pardon"] }`. You can't
  set, clear or break them. Search `content/dilemmas/` for `set_flags` to find
  them.
- A `followup`, and a voice's `dilemma`, must be one of your own.
- A dilemma's `image` is a picture in your pack, or else one of the game's
  own, such as `events/foreign.png`.

## What a pack can't have

- `[[crisis]]`, `unlock`, or a `world.toml` or any other game file.
- Links to files outside its folder, or paths that lead out of it.
- Numbers over 1000 either way, text files over 1 MB, pictures over 64 KB, or
  more than 500 files.

## When something is wrong

Every pack goes through the same checks as the game's own content. One with a
mistake is left out, with the file and the reason; the game and the other
packs carry on without it:

```
ERROR dilemmas/lighthouse.toml: dilemma 'last_keepers': flag 'blanket_pardon' belongs to the main game: a pack can read it, not change it
```

The card shows the start of what is wrong; `polsim validate --pack` prints
every problem at once. Warnings (`warn`) don't
stop a pack from playing. `--strict` counts them as mistakes, and `--json` is
for scripts.

## Saves and replays

A game remembers the packs it was started with, in its save and its replay.
If one is gone, or its dilemmas have been edited since, the save won't open
and says which pack it needs. Changing a voice or a picture doesn't matter.
A game without packs is exactly the game it was before packs existed: the
same seeds, saves and replays.
