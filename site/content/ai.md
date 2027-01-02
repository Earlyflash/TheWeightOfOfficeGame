+++
title = "How we use AI"
description = "Where AI was used to make The Weight of Office, and where it wasn't."
path = "ai"
[extra]
banner = "generated/renders/parliament-glass-forum.png"
banner_alt = "One of Calder’s parliament buildings at dusk, drawn by the game."
+++

This game would never have happened without AI. It has one developer, Paul,
who decides what the game is, what goes into it and what gets released. Most
of the making is done by Claude, an AI model from Anthropic, working to his
direction.

## Where we used it

| | |
|---|---|
| **Code** | Written almost entirely by Claude. |
| **Decisions and story** | Written with Claude, to rules about fairness and fiction that anyone can read. |
| **Pictures** | Pixel art drawn by code that Claude wrote. We didn't use an image generator. |
| **Music and sound** | Played by the game's own code, note by note, which Claude wrote. We didn't use a music generator. |
| **Narration** | An AI voice made with Piper, a speech generator, and trained on Cori Samuel's recordings. It's the only other AI tool we used. It reads the papers on your desk, and what came of your decisions, in builds that include narration. |
| **This website** | Written and built with Claude too. |

## Where we didn't

**There's no AI model running in the game.** Your ministers, the newspapers and
the voters follow written rules, with some chance mixed in. Nothing you do in
the game is sent to an AI to get an answer.

## How we check it

Automatic checks test each change before it goes in. They catch broken
rules, missing arguments and choices that are too obviously the best one. They
don't catch everything, so if something reads badly or seems unfair, please
[tell us](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/new?template=feedback.yml).

[How we build the game](/how-we-build/) shows the whole route from an idea to a
release. You can see the work itself: the
[code and its full history](https://github.com/Earlyflash/TheWeightOfOfficeGame)
are public, and so are
[the instructions we give the AI](https://github.com/Earlyflash/TheWeightOfOfficeGame/blob/main/CLAUDE.md).
