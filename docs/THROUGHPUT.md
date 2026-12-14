# Throughput report

How the work on this repo is going, mostly done by Claude (overnight builds,
daytime builds, tidy-ups). It is for tuning the pipeline with evidence: run
times, idea sizing, CI cost (#275).

- **Script:** `scripts/throughput.py` (Python standard library plus `gh api`;
  read-only). Run it locally with a logged-in `gh`:
  `python3 scripts/throughput.py --weeks 8 --out /tmp/throughput`. It takes
  about a minute and writes `throughput.md`, `throughput.html` and
  `throughput.json`.
- **Schedule:** `.github/workflows/throughput.yml`, daily at 06:50 UTC (after
  the tidy-up) and on demand (Actions, *Throughput report*, *Run workflow*).
  The tables are the run's job summary; the HTML page and the JSON are the
  `throughput-report` artifact, kept 30 days. Compare JSON from two runs to see
  a trend over more weeks than one report covers.
- **Where it is shown:** the Actions run, not the public website. The repo is
  public, so the numbers are not secret, but they're about the pipeline, not
  the game.

## Weekly metrics

Weeks are ISO weeks in UTC; the newest is the current, partial week. An event
counts in the week it happened.

| Column | Definition |
|---|---|
| Merged into next | PRs with base `next` merged that week (build PRs). |
| Merged into main | PRs with base `main` merged that week (batch, release and `admin/` PRs). |
| Of which Claude | Merged PRs (either base) whose body carries a Claude Code attribution line. |
| Ideas closed | Issues of type Idea closed that week (they close when their batch reaches `main`). |
| Releases | GitHub releases published that week. |
| Claim → PR | Median hours from an idea's first "Working on this in \`branch\`" comment to its PR opening, for PRs merged into `next` that week. Only PRs whose body links an issue (`Closes #N`, `Part of #N`) and whose claim came before the PR count. |
| PR open → merged | Median hours from a PR opening to merging, for PRs merged that week (either base). |
| fix: PRs | Merged PRs whose title starts with `fix`: rework after a feature. |
| Reverts | Merged PRs whose title starts with `Revert`. |
| Closed unmerged | PRs closed without merging that week: abandoned or replaced work. |
| CI runs / CI failed | Completed GitHub Actions runs started that week (all workflows), and those that ended in failure. Cancelled runs are not failures. |
| CI minutes | Sum of each run's wall-clock time, start to last update. This overstates billed time for runs that waited in a queue and understates it for parallel jobs; it is a trend, not a bill. |
| CI min / merge | CI minutes divided by PRs merged into `next`. |

## Idea queue

A snapshot of open Idea issues when the report ran: counts by Priority, Stage
(an `in-test` label counts as In test; no Stage counts as Todo) and Area; the
median age of Todo ideas since they were filed; and the median days In test
ideas have waited since they got the `in-test` label.

## Not covered

Token or session cost per idea isn't in the GitHub API; build PRs report it
in their *Run cost* section. Runs that hit the overnight curfew leave no
GitHub trace either; the 06:05 tidy-up's summary has them.
