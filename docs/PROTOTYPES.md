# Prototypes

Directions for the core experience. They share the same `sim` engine
and content model; they differ in how much the player sees and controls.

## A — "The Desk" (playable now)

Card-by-card dilemmas with hidden consequences. Stats on the left, chronicle
on the right, one decision per quarter. Elections every 12 quarters.

- **Status:** playable in the GUI (`cargo run -p game`) and terminal
  (`polsim play`). 39 dilemmas across 7 linked arcs, explained consequences,
  probabilistic delayed consequences, callbacks to earlier decisions.
- **Question it answers:** is the moment-to-moment decision fun with only
  text and numbers?
- **Toggle:** "Advisor estimates" shows immediate effects. Test both — hidden
  effects feel more tense; visible effects feel more strategic.

## B — "The Cabinet" (merged into A)

Your ministers are characters with their own agendas and loyalty. Each
dilemma comes with two or three ministers each *recommending* a different
option. Siding with a minister raises their loyalty; repeatedly overruling
them leads to resignations, leaks or a leadership challenge.

- **Status:** done and merged into A: per-option advice for/against,
  confidence meters, resignations (hit Press), cabinet-collapse ending.
  Next: ministers with personal arcs (a minister's scandal, a leadership
  challenge from your own finance minister).
- **Question:** do personalities make choices more memorable than numbers?

## C — "The Budget Room" (exploratory)

Between dilemmas, once a year, set a few sliders (tax rate, welfare,
defence, infrastructure). Sliders feed per-turn drift, so policy creates the
pressures that dilemmas then test.

- **Status:** the sim half is built and switched off (#202, `[[policies]]` in
  `docs/CONTENT.md`); the screen is #203 and the rebalance #204.
- **Engine work needed:** derived drift (`per_turn` computed from policy
  levels), a policy screen in the GUI.
- **Question:** does a systemic layer add depth or just friction?

## D — "The Cabinet Room" (throwaway prototype)

The ministers argue one dilemma live, in speech bubbles on a timer, while
you cut in. Built to find out whether that is fun before designing it
properly.

- **Try it:** `cargo run -p game -- --cabinet-room [--seed N]`. Screenshots
  of a moment: add `--scene-time S --screenshot out.png`
  (`docs/screenshots/cabinet-room-*.png`).
- **What it is:** the Selm dock strike, hard-coded in
  `crates/game/src/screens/cabinet_room.rs`. Labour, Interior and Finance
  each push their option, a line every couple of seconds, and a new line
  can cut the last one short. You can **back** a minister (they speak next,
  harder), **cut someone off** (silenced for 8 s, and they remember), ask
  **"what are the numbers?"** (Fenn briefs and the room goes quiet) or
  **call it**. The Chief of Staff presses at 0:40, insists at 1:10, and at
  1:30 the meeting runs out: not deciding lets the strike run its course.
  Each minister then reacts to how they were treated. Pacing is seeded
  (`sim::rng::Rng`) and nothing touches `crates/sim` or the normal game.
- **Playtest note (overnight build, 2 Dec 2026; scripted and screenshot
  runs only, no human session yet):**
  - *Worked:* the room feels alive at a glance; two bubbles overlapping
    and one cut mid-sentence reads as an argument rather than a menu, and
    it fits the pillar of only seeing the world through your ministers.
    The clock makes "let it run its course" an honest default instead of a
    button. Reactions to being cut off or backed give the cabinet's
    loyalty something human to hang on.
  - *Didn't:* at a reading pace the 90 seconds is short; players who read
    every line will feel rushed, which clashes with a text-heavy game and
    with accessibility (#54, #63). With only four lines per minister the
    loop repeats by the end, so a real version needs far more writing per
    dilemma, about three times the current advice text. Backing and cutting
    have no effect on the real sim yet, so the stakes are only felt.
  - *Verdict:* **change, then keep as an occasional set piece.** Don't turn
    every dilemma into a live scene. Use it for a few big moments (a
    strike, a crisis, a leadership challenge), with a pause key or a
    "time pressure off" option, and wire backing and cutting off into
    minister confidence. Needs a human playtest before that design work.

## Evaluation

For each prototype: 3 human playthroughs + the balance report. Keep what
makes people say "one more quarter".
