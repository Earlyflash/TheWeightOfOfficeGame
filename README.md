# The Weight of Office

**A political-leader game where you only see the world through your ministers.**

You lead the Republic of Calder, a small fictional democracy. Every quarter a
crisis lands on your desk, your cabinet argues about it, and every answer
costs someone something. There is no raw dashboard: each number reaches you
through a minister with an agenda, who may spin it, bury it or leak it.
Learning whom to trust is the game.

![status: prototype](https://img.shields.io/badge/status-prototype-orange)
![platforms: Windows | Linux](https://img.shields.io/badge/platforms-Windows%20%7C%20Linux-blue)
[![CI](https://github.com/Earlyflash/TheWeightOfOfficeGame/actions/workflows/ci.yml/badge.svg)](https://github.com/Earlyflash/TheWeightOfOfficeGame/actions/workflows/ci.yml)

![A dilemma on the desk: a minister briefs you while the cabinet argues for and against each option](docs/images/readme/desk.png)

| | |
|---|---|
| ![The cabinet room: ministers around the table argue over the dilemma in speech bubbles](docs/images/readme/cabinet-room.png) | ![The morning papers report on your decision and how the country took it](docs/images/readme/newspaper.png) |
| ![The ministries overview: each department's state as its minister reports it](docs/images/readme/ministries.png) | ![Election night: the seats fill in as the count comes in](docs/images/readme/election-night.png) |
| ![The game-over card's decision map: every choice you made and where it led](docs/images/readme/decision-map.png) | |

<!-- readme-shots:version -->
Screenshots from v0.0.8.
<!-- /readme-shots:version -->

## Features

- **Briefings, not meters.** Finance, Interior, Labour and the rest report on
  their own brief, each slanted toward what they want you to do. Polls give an
  independent but noisy second opinion.
- **Dilemmas with no right answer.** More than 150 dilemmas, each with 2 to
  5 options. Every option has a case for it, and a cost.
- **A government, not a genie.** Ministers argue for and against every
  option. Overrule them too often and they resign; lose three and the
  government falls.
- **Consequences echo.** Decisions set flags that shape later crises, and
  unintended side effects can arrive quarters later, with the game telling
  you which choice caused them.
- **Coalition arithmetic.** Keep workers, business, farmers, the young, retirees
  and the army on side for two terms without bankrupting the state or
  losing the streets.
- **Pixel-art cabinet room.** Ministers sit around the table and speak in
  speech bubbles.
- **Fictional country, real issues.** Recognisable problems, invented people
  and places, and every option defensible by someone.

## Play it

The game is an early prototype for Windows 10/11 and Linux (x86_64).

1. Download the latest build from
   [**Releases**](https://github.com/Earlyflash/TheWeightOfOfficeGame/releases).
2. Unzip it and keep the `content` folder next to the program.
3. Run `leader.exe` (Windows) or `./leader` (Linux).

Builds are not code-signed yet, so Windows SmartScreen will warn you: choose
**More info**, then **Run anyway**. The [tester guide](docs/TESTERS.md) has
the details.

## Feedback

Playtest notes are the most useful thing you can send. Use the issue forms:

- [Ask a question](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/new?template=question.yml)
  about the game. We answer in public, because we work in the open.
- [Share feedback](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/new?template=feedback.yml)
  on how a game felt, a dilemma that worked or didn't, or an idea.
- [Report a bug](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/new?template=bug_report.yml)
  if something crashed or looked wrong.

## Build from source

You need a recent stable Rust toolchain ([rustup](https://rustup.rs/), edition
2024). On Debian or Ubuntu, also install
`libxkbcommon-dev libwayland-dev libx11-dev`.

```sh
cargo run -p game                         # play the desktop game
cargo run -p polsim -- play --reveal      # play in the terminal
./scripts/check.sh                        # every quality gate
./scripts/package.sh                      # build dist/<os>/ for testers
```

| Path | What |
|---|---|
| `crates/sim` | Deterministic rules engine (headless) |
| `crates/polsim` | Content validator, balance simulator, terminal player |
| `crates/game` | Desktop front-end (egui), binary `leader` |
| `content/` | Dilemmas and world data in TOML ([schema](docs/CONTENT.md)) |
| `docs/` | [Design](docs/DESIGN.md), [core pillar](docs/DESIGN_PILLAR.md), [prototypes](docs/PROTOTYPES.md) |

## How it gets built

[![Nine rooms in a parliament building show the route from an idea, through the queue, an AI agent's build, the checks, the next branch, Paul's decision and the closed issue, to the weekly release and its players](docs/images/how-we-build/route.png)](docs/HOW_WE_BUILD.md)

[How we build the game](docs/HOW_WE_BUILD.md) follows an idea from a GitHub
issue to a release, and says what happens to ideas from other people.

## Contributing

Read [CONTRIBUTING.md](CONTRIBUTING.md) for branch, commit and pull-request
rules, and [CLAUDE.md](CLAUDE.md) for the rules on writing dilemmas. What has
changed is in [CHANGELOG.md](CHANGELOG.md); how builds are cut is in
[RELEASING.md](RELEASING.md).

## Licence

Copyright © 2026 Paul (Earlyflash). All rights reserved; see
[LICENSE](LICENSE). The source is public so you can read it, build it and send
feedback, but the code, writing and art may not be reused or redistributed
without permission.
