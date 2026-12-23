# Changelog fragments

Every PR with a user-facing change adds **one new file** here instead of
editing `CHANGELOG.md`. New files never conflict, so parallel PRs merge
cleanly. At release time `scripts/prepare-release.sh` folds all fragments into
`CHANGELOG.md` under the new version and deletes them.

- **Name:** your branch's feature name, e.g. `changes/central-bank.md` for
  `feat/central-bank`. Any unique `*.md` name works.
- **Content:** one or more Keep a Changelog sections, each a `### ` heading
  (`Added`, `Changed`, `Deprecated`, `Removed`, `Fixed` or `Security`)
  followed by bullets written for players and testers:

  ```md
  ### Added

  - The central bank: the Governor can warn you off a spending spree, and
    ignoring her can cost you the currency. (#123)
  ```

- **Issue:** every bullet ends with the GitHub issue it comes from, `(#123)`,
  or `(#123, #124)` for more than one: the same number as `Closes #N` or
  `Part of #N` in the PR, not the PR's own number. The release notes turn it
  into a link, and `check.sh` fails without it.
- No user-facing change (CI, refactors, docs for contributors): no fragment.

Preview the next release's notes with `scripts/changelog.sh`. `check.sh` runs
it too, so a malformed fragment fails the gate.
