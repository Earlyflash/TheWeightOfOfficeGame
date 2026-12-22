<!--
PR title: Conventional Commits, e.g. `feat: add flood arc` or `fix: clamp approval at 0`.
It becomes the squash-merge commit message. One idea or fix per PR; keep it small.
-->

## What changed

<!-- What and why, in a few lines. Required for feat: and fix: PRs (CI checks it):
     link the issue with "Closes #N", or "Part of #N" for one step of a bigger idea.
     Merging then closes the issue. -->

Closes #

## Outcome

<!-- Ideas only: what was built against the issue's "Done when", and anything left over. -->

## Balance

<!-- Before/after numbers from `cargo run --release -p polsim -- balance --json`.
     Write "No sim or content change" if neither crates/sim nor content/ was touched. -->

| Policy | Win rate before | Win rate after | Dominant options before | Dominant options after |
|---|---|---|---|---|
|  |  |  |  |  |

## Screenshot

<!-- UI changes only:
     xvfb-run -a cargo run -p game -- --seed 3 --autoplay 2 --estimates --screenshot shot.png
     Then check the screenshots against docs/UI_CHECKLIST.md and say so here.
     Delete this section if the UI did not change. -->

## Checklist

- [ ] `./scripts/check.sh` passes locally (default `BALANCE_RUNS`)
- [ ] Branch is `feat/<feature>`, `bugfix/<feature>` or `admin/<feature>` and rebased on `next` (build PRs) or `main`
- [ ] PR title and commits follow Conventional Commits
- [ ] User-facing change described in a new `changes/<feature>.md` fragment, each bullet ending with its issue `(#N)` (not in `CHANGELOG.md`)
- [ ] Content changes: every option has a `why`, an `outcome`, a minister against it and an honest `lean`; no dangling flags
- [ ] `balance.toml` and `docs/DECISION_TREE.md` not edited (both are updated at release)
- [ ] Body links the issue with `Closes #N` (or `Part of #N`); idea PRs have an `## Outcome` section
- [ ] UI changes: screenshots checked against `docs/UI_CHECKLIST.md`
- [ ] No secrets, `.env` files or build output committed
