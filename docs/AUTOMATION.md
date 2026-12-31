# Automation pipeline

The same route in plain words and pictures: [HOW_WE_BUILD.md](HOW_WE_BUILD.md).

Goal: a loop that finds ideas and implements them without a human in the
loop, while keeping `main` always shippable. Humans set direction (design
docs, `balance.toml` targets) and review merged results.

```
          ┌──────────────┐  GitHub issues (idea)   ┌────────────────┐
 signals ─▶   IDEATE     ├────────────────────────▶   IMPLEMENT     │
          └──────────────┘                          │ (branch + PR)  │
   balance report,                                  └───────┬────────┘
   validator warnings,                                      │
   design docs, playtest notes                              ▼
                                                    ┌────────────────┐
                                                    │     GATES      │
                                                    │ scripts/check.sh│
                                                    │ + screenshot    │
                                                    └───────┬────────┘
                                                            ▼
                                                 review (human, for now) → merge
```

## Stages

1. **Ideate** (`scripts/auto/ideate.sh`) — Claude Code headless reads the
   design docs, the content inventory, validator warnings and the JSON
   balance report, and files N GitHub issues of type Idea (format and
   labels in `ideas/README.md`). Ideas are
   small and concrete: "new dilemma chain about X", "rebalance dilemma Y
   whose option 2 is dominant", "new mechanic Z (engine)".
2. **Pick** (`scripts/auto/next-idea.sh`) — the next idea is the open
   Idea issue opened by the repo's owner (never anyone else's; `ideas/README.md`,
   "Ideas from other people") that is unclaimed and not in test, Overnight-Safe = Yes, whose
   `Depends on:` issues are all closed or in test, that no open PR closes or links and whose Area no
   open PR is working in, with the highest Priority, then the lowest issue
   number. Fields are read from the API (`issue_field_values`).
3. **Implement** (`scripts/auto/implement.sh <issue>`) — in a fresh git
   worktree/branch, claims the issue (Stage or the `in-progress` label) with a comment naming
   the branch, then Claude Code implements that issue, runs
   `scripts/check.sh` until green, commits and opens a PR whose body says
   `Closes #<issue>`, with an `## Outcome` section and the before/after
   balance numbers. The issue closes when the work reaches `main`.
4. **Gates** — CI re-runs `scripts/check.sh` on Linux and Windows. Failing
   PRs are never merged.
5. **Merge** — build PRs target the integration branch `next` and merge
   themselves (squash) once CI passes; a workflow marks their issues in test. Paul
   reviews and merges `next` into `main` in batches through one PR that
   `scripts/auto/promote-next.sh` keeps current (CONTRIBUTING.md, "Batching
   through next"). Nothing auto-merges into `main`.

## Why it's safe to let agents loose

- Content is data with a strict schema (`deny_unknown_fields`) and a
  validator — malformed or dangling content can't merge.
- The balance simulator is an objective fitness function: thousands of bot
  games per check catch "solved" dilemmas, dead content and difficulty drift.
- RATCHET targets in `balance.toml` mean quality can only go up. PRs never
  edit them; each release tightens them once to what the content achieves
  (`polsim balance --tighten` in `scripts/prepare-release.sh`).
- Parallel PRs don't conflict on shared files: the changelog is fragments in
  `changes/`, and `docs/DECISION_TREE.md` is regenerated at release (CI
  uploads a current copy as the `decision-tree` artifact).
- The deterministic sim makes every failure reproducible from a seed.
- `--screenshot` lets agents visually verify UI changes.

## Balance history

Every green implementation records its balance numbers in
`reports/history/<idea-slug>.jsonl` (one JSON line per bot policy: date,
base commit, runs, seed, win rate, mean turns, ending mix, dominant and
never-fired counts). `implement.sh` writes it after `check.sh` passes, so it
lands in the idea's PR; `check.sh` never writes it. Files are per idea so
parallel PRs don't conflict.

`polsim history` prints the trend as a table (with the win-rate change since
the previous entry per policy), and `ideate.sh` includes it in the signals,
so the idea generator sees drift across PRs, not one snapshot. Format:
`reports/README.md`.

## Running it

```sh
scripts/auto/ideate.sh 5          # file 5 idea issues
scripts/auto/next-idea.sh --all   # print the build queue
scripts/auto/implement.sh 42      # implement issue #42 → PR that closes it
scripts/auto/loop.sh              # top up ideas + implement the next one, once
```

These scripts need an authenticated GitHub CLI (`gh auth login`). Claude
Code cloud sessions usually have no `gh` login: there, agents read and write
issues with the GitHub MCP tools and apply the same picking rule by hand.

For unattended running, schedule `loop.sh` (cron, a systemd timer, or a
Claude Code scheduled task). Start with one run a day and read the PRs.

The project's own scheduled tasks are Claude Code cloud runs: an overnight
build (01:05 and 03:05 London, no new build after 03:30, stop by 04:30) that
picks the next idea issue by the rule above and opens one PR into `next`
with auto-merge on, and a 06:05 tidy-up that rebases open PRs onto `next`,
puts stuck or abandoned ideas back to Todo, writes our own issue from each
outside idea Paul labelled `accepted`, and runs
`scripts/auto/promote-next.sh` to refresh the batch PR into `main`. Neither
ever merges into `main`.

On GitHub, the Weekly release workflow (Tuesdays 07:00 UTC) releases what
Paul has merged into `main` from `next` since the last tag; see `RELEASING.md`. The next
06:05 tidy-up then syncs that release commit back into `next`.

The Release candidate soak workflow (nightly 05:10 UTC, or run it by hand)
packages and tries the build the next release would ship;
`scripts/prepare-release.sh` warns when a release hasn't soaked. See
`RELEASING.md`.

The Throughput report workflow (daily 06:50 UTC, or run it by hand) shows how
all this is going: merges, cycle time, rework, CI minutes and the idea queue,
week by week. Read it in the run's summary; definitions in `THROUGHPUT.md`.

## Next steps

- [ ] LLM playtester: an agent plays N games via `polsim play` and writes
      qualitative notes ("this chain was boring", "tone too one-sided") as
      idea issues — a signal the bots can't give.
- [ ] Screenshot diffing in CI for GUI changes.
- [x] Auto-merge build PRs into `next`; Paul batch-merges `next` into `main`.
- [x] Track balance metrics over time (append JSON to `reports/`).

## Cloud build box

Claude Code cloud sessions run on the cloud environment's setup script,
`scripts/cloud-env-setup.sh`, pasted into the environment's **Setup script**
box. It installs the GUI and screenshot packages (with the docker apt source,
which can hang `apt-get update`, moved aside) and compiles every dependency
into `/opt/cargo-target`. The platform snapshots the box afterwards, so new
sessions start with all of that done. Each session still runs
`scripts/cloud-setup.sh`, which moves the cache into `./target` (a symlink would point outside the
session's working directories, so reading it raises permission prompts) and compiles
just the workspace crates: about 10 seconds instead of about 3 minutes.

`scripts/check.sh` builds polsim with the `gate` profile (release speed, no
LTO, incremental), so a rebuild after an edit takes seconds rather than ~50.
The balance results are identical to a `--release` build.

Paste the script again when it changes. The snapshot also refreshes itself
about once a week.
