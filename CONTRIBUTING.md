# Contributing

`CLAUDE.md` is the contract for game rules, content and determinism. This file
covers how changes get into `main`. Humans and automation agents follow the
same rules. For the whole route in pictures, from an idea to a release, see
[How we build the game](docs/HOW_WE_BUILD.md).

## Suggesting an idea

Anyone can suggest something: a dilemma, a feature, a fix.

1. **Open an issue** with the
   [Idea](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/new?template=idea.yml),
   [Feedback](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/new?template=feedback.yml) or
   [Bug report](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/new?template=bug_report.yml)
   form. Say what it adds and why; you don't need to know the code.
   Just asking? Use the
   [Question](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/new?template=question.yml) form.
2. **Paul reads it.** Nothing is built from it automatically. If he wants it
   in the game he adds the `accepted` label. An issue without the label
   stays open as a suggestion, and may never be built.
3. **We write our own issue from it**, with the priority and design decisions
   filled in. It names you and links to yours, and the work follows that
   issue, so editing yours later doesn't change what gets built. The result
   can differ from what you suggested.
4. **When it is built** and merged into `main`, your issue gets a comment
   saying so and is closed. The game is released weekly.

Much of this game is built by automated agents, which is why there is a
person between a suggestion and the build queue. Pull requests from outside
are read by Paul and never merge by themselves; please open an issue before
you write one.

## Branches

- Name every branch after its feature: `feat/<feature>` for new work,
  `bugfix/<feature>` for fixes, `admin/<feature>` for tooling and
  housekeeping (e.g. `feat/flood-arc`, `bugfix/approval-clamp`,
  `admin/release-v0.2.0`).
- Never use auto-generated names such as `claude/...` or `auto/...`.
- Branch from the latest `next` (see "Batching through next"), and rebase on
  it before asking for review. Release PRs branch from `main`.
- Never force-push `main` or `next`. Force-pushing your own feature branch
  after a rebase is fine.

## Commits and PR titles

Use [Conventional Commits](https://www.conventionalcommits.org/):

| Type | For |
|---|---|
| `feat:` | New gameplay, content or features |
| `fix:` | Bug fixes |
| `docs:` | Documentation only |
| `refactor:` | Code changes that don't change behaviour |
| `test:` | Adding or fixing tests |
| `admin:` | Tooling, CI, dependencies, releases, repo housekeeping |

An optional scope is fine (`feat(content): add flood arc`), and `!` marks a
breaking change (`feat!: new save format`). The PR title must follow the same
format, because it becomes the squash-merge commit message. CI checks it.
`admin:` used to be called `chore:`; CI still accepts `chore:` for older PRs.

## Pull requests

- One idea or fix per PR. Keep it small and focused.
- Ideas are GitHub issues of type **Idea** with the fields Priority, Effort,
  Area and Overnight-Safe, and an optional `Depends on: #N` line (format in
  `ideas/README.md`). Adding or re-ranking an idea needs no PR.
- Before starting an idea, set its Stage and built-in Status to In progress
  (commands in `ideas/README.md`) and comment with your branch. Never start an issue that is
  already claimed or linked to an open PR.
- A `feat:` or `fix:` PR must link its issue: `Closes #N` in the body (or
  `Part of #N` for one step of a bigger idea). CI checks it. Idea PRs also
  have an `## Outcome` section. Merging into `next` marks it in test, and it closes when it reaches `main`; if a PR is closed
  unmerged, set its issue back to Stage Todo and Status Backlog.
- Fill in the PR template: what changed, before/after
  `polsim balance --json` numbers, and a screenshot for UI changes.
- `./scripts/check.sh` must pass, locally and in CI.
- Describe user-facing changes in a new fragment, `changes/<feature>.md`
  (see `changes/README.md`), each bullet ending with its issue, `(#N)`.
  Don't edit `CHANGELOG.md`.
- A PR that adds a feature players can see also adds its card to the
  website's Features page: a `[[feature]]` in `site/data/features.toml`
  with `version = "unreleased"` and a screenshot from `docs/screenshots/`.
- Leave the shared generated files to the release PR, so parallel PRs don't
  conflict: don't commit `docs/DECISION_TREE.md`, and don't tighten the
  RATCHET values in `balance.toml` (never loosen them either).
- PRs are squash-merged, and the branch is deleted after merge.

## Batching through next

`next` is the integration branch. Paul reviews and merges it into `main` in
batches, instead of merging every build PR one by one.

- **Build PRs** (`feat/`, `bugfix/`) target `next`. Enable auto-merge
  (squash) when you open one: it merges itself once both CI gates pass. No
  approval is needed on `next`.
- **Up to date before merging:** the `next` ruleset only merges a PR that
  contains the latest `next`, so two builds that pass alone can't break it
  together. When `next` moves, `.github/workflows/update-behind-prs.yml`
  merges it into every auto-merge PR that fell behind, as the release bot
  app, and CI re-runs there.
  A PR that conflicts is left for the 06:05 tidy-up to rebase. The main ->
  next sync goes through a throwaway `admin/sync-main-into-next` branch,
  since `main` itself is never up to date with `next`.
- **Issues:** when a build PR merges into `next`,
  `.github/workflows/in-test-on-next.yml` marks its `Closes #N` issues in
  test (the `in-test` label, and Stage *In test*) and removes `in-progress`;
  they stay open, and pickers skip them. When the batch PR merges into
  `main`, `.github/workflows/close-issues-on-main.yml` closes every issue the
  carried build PRs close.
- **The batch PR:** `scripts/auto/promote-next.sh` (run by the 06:05 tidy-up)
  opens or refreshes one `admin: merge next into main` PR listing every build
  it carries. Paul reviews it and merges it with **Create a merge commit**,
  not squash, so the two branches stay in step. Only Paul merges into `main`;
  never enable auto-merge on a PR into `main`.
- **Straight to main:** release PRs and repo `admin/` PRs may still target
  `main`. The same script then opens `admin: sync main into next`, which
  merges itself with a merge commit.
- **Dropping a build** before the batch merge: revert its squash commit on
  `next` with a PR into `next`.
- Repo settings for all this (auto-merge, the `next` ruleset with its
  up-to-date rule, merge commits for the batch PR) are applied once by `scripts/setup-next-branch.sh`.

## Hygiene

- Never commit secrets, `.env` files, keys or build output (`target/`,
  `dist/`). Keep `.gitignore` current when you add tooling that writes files.

## Releases

- Versions follow [SemVer](https://semver.org/) and are tagged `vMAJOR.MINOR.PATCH`
  (first release: `v0.1.0`).
- Releases are weekly and automatic: every Tuesday, if a `next` -> `main`
  batch has been merged since the last release, the Weekly release workflow
  prepares, commits and tags what is unreleased on `main`
  (next patch version), and the Release workflow builds Windows and Linux
  archives and publishes a GitHub Release. By hand: run
  `scripts/prepare-release.sh <version>`, merge that PR, then
  `scripts/tag-release.sh [version]`. Full steps in [RELEASING.md](RELEASING.md).
  Agents never push tags.
