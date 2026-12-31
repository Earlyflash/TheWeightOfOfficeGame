# Releasing

Tester builds are published as GitHub Releases by
`.github/workflows/release.yml` whenever a SemVer tag `v*` is pushed. Nothing
is released from a branch push. Tags come from two places only: the weekly
release workflow (below), and Paul. Agents never push tags.

## Weekly releases

`.github/workflows/weekly-release.yml` runs every Tuesday at 07:00 UTC. If
a `next` -> `main` batch PR has been merged since the last tag, and `main`
has fragments in `changes/` that haven't been released, it:

1. runs `scripts/prepare-release.sh` for the latest tag's patch + 1;
2. refreshes the README screenshots with `scripts/readme-shots.sh` (a shot
   that fails to render keeps its old image and warns; it never stops the
   release);
3. runs `scripts/check.sh` on the result (it stops here if the gate fails);
4. commits `admin: release vX.Y.Z` straight to `main` through the API
   (`scripts/auto/api-commit.sh`, so GitHub signs it);
5. tags that commit, which starts the Release workflow below.

Otherwise the week is skipped: a PR merged straight into `main` (an
`admin/` one, say) doesn't start a release on its own. You still decide what
reaches `main` by merging the batch PR; the workflow only releases it. If `main` holds a release commit that was never tagged (you
merged one by hand, or a run stopped half way), the next run just tags it.

To release now, or a minor/major version, use **Actions -> Weekly release ->
Run workflow**. Given a version such as `0.1.0` it releases whatever is
unreleased on `main` even without a batch merge. The manual steps
under "Cutting a release" still work too.

### Setup (once)

The workflow acts as a GitHub App, because the default `GITHUB_TOKEN` can't
get past `main`'s ruleset and a tag it pushes doesn't start other workflows.

1. **Create the app:** GitHub -> Settings -> Developer settings -> GitHub Apps
   -> New GitHub App. Name it e.g. "Weight of Office release bot", any
   homepage URL, untick **Webhook -> Active**. Repository permissions:
   **Contents: Read and write**, and **Pull requests: Read and write** for the
   website's weekly statistics (Metadata: read-only is added for you).
   "Only on this account". Create it, note the **App ID**, then **Generate a
   private key** (a `.pem` downloads).
2. **Install it** (the app's page -> Install App) on this repository only.
3. **Store the credentials** in the repo:
   ```sh
   gh variable set RELEASE_APP_ID --body <app id>
   gh secret set RELEASE_APP_PRIVATE_KEY < path/to/key.pem
   ```
   then delete the `.pem`.
4. **Let it past `main`'s ruleset:** Settings -> Rules -> Rulesets ->
   "Default Rules" -> Bypass list -> Add bypass -> the app, **Always allow**.
   Or with `gh`:
   ```sh
   APP_ID=<app id>
   gh api repos/{owner}/{repo}/rulesets/28347539 --jq '{bypass_actors}' |
     jq --argjson id "$APP_ID" '.bypass_actors += [{actor_id: $id, actor_type: "Integration", bypass_mode: "always"}]' |
     gh api -X PUT repos/{owner}/{repo}/rulesets/28347539 --input -
   ```
5. Test it: **Actions -> Weekly release -> Run workflow**. With nothing new on
   `main` it reports "No release this week" and stops; that proves the token.

`.github/workflows/update-behind-prs.yml` uses the same app (Contents only)
to merge `next` into PRs that have fallen behind it.

## Release candidate soak

`.github/workflows/rc-soak.yml` tries the build before you release it. Every
night (05:10 UTC, though GitHub often starts it hours late) it packages
`next` for Linux and Windows as `vX.Y.Z-rc.<run>`, plus `main` while a merged
batch waits there for its release. It launches each package, walks its
screens (three window sizes on Linux; one on Windows, whose runners take 20
seconds a screen), plays whole games and loads every past release's saves. It
takes about 15 minutes. The packages
are workflow artifacts, kept for 7 days and never published. No agent is
involved; look at it only when it fails, or run it by hand from
**Actions -> Release candidate soak**.

`prepare-release.sh` looks for a green soak from the last 24 hours, on both
systems, of the same game files (`crates/`, `content/`, `Cargo.toml`,
`Cargo.lock`) as the commit being released. Without one it prints a red
**NOT SOAKED** warning (an annotation and a summary line in the weekly
release) and carries on, so a late cron can't block a release. Check by hand
with `scripts/rc-soak.sh check origin/main`.

## What the workflow does

1. **verify**: the tag (e.g. `v0.1.0`) must be SemVer, must equal the
   workspace `version` in `Cargo.toml`, and `CHANGELOG.md` must have a
   non-empty `## [0.1.0]` section. Otherwise it stops before building.
2. **voice**: makes the narration clips from the words being released, or
   reuses the ones whose words haven't changed (`docs/VOICE.md`). If this fails
   because a download was down, re-run the failed jobs.
3. **build**, on Windows and Linux (Ubuntu 22.04, for an older glibc):
   `scripts/package.sh`, then an archive. It doesn't rerun `scripts/check.sh`:
   the tagged commit already passed it, in its PR's CI or in the weekly
   release workflow (CI skips the `admin: release v…` commit for that reason):
   - `the-weight-of-office-v0.1.0-windows-x86_64.zip`
   - `the-weight-of-office-v0.1.0-linux-x86_64.tar.gz`

   Each holds `leader`/`leader.exe`, `content/` (dilemmas, world, portraits),
   `audio/voice/` (the narration, about 33 MB),
   a tester `README.md` (from `docs/TESTERS.md`) and `CHANGELOG.md`.
4. **smoke**, on clean Ubuntu 22.04, Ubuntu 24.04 and Windows machines:
   downloads each archive, unpacks it and launches the real binary as a
   tester would (`scripts/smoke-test.sh`: files and narration present, libraries found, an
   autoplay run with a screenshot, a player's launch that stays up with no
   crash log), then walks its screens (`scripts/ui-walk.sh --quick`). If any
   of it fails, nothing is published. Screenshots are kept as artifacts.
5. **publish**: creates the GitHub Release with both archives
   and `SHA256SUMS.txt`, nothing else. The website shows each version's
   screenshots, read from `docs/images/readme/` at its tag
   (`docs/WEBSITE.md`). The notes are the version's `CHANGELOG.md` section
   (`scripts/release-notes.sh`, which fails if it has no entries), the test
   bots' table for that version, plus a short note for testers. A tag with a
   suffix such as `v0.2.0-rc.1` is marked as a pre-release.

## Cutting a release

```sh
git switch main && git pull
git switch -c admin/release-v0.2.0
scripts/prepare-release.sh 0.2.0     # see below
scripts/readme-shots.sh              # README screenshots of this build (Linux without a desktop: xvfb-run -a)
git diff                             # read the notes as testers will see them
git commit -am "admin: release v0.2.0"
git push -u origin admin/release-v0.2.0   # open a PR, let CI pass, squash-merge it

git switch main && git pull
scripts/tag-release.sh 0.2.0         # asks y/N, then tags and pushes: starts the Release workflow
```

`scripts/tag-release.sh` runs on your own machine, since cloud sessions can't
push tags. The version is optional (`0.2.0` or `v0.2.0`); without it the
script bumps the patch number of the latest `vX.Y.Z` tag (`v0.0.1` → `v0.0.2`).
Before it asks, it checks that you are on `main` with a clean tree and no
unpushed or unpulled commits, that the tag is new locally and on `origin`,
and that `Cargo.toml` and `CHANGELOG.md` are at that version (the same checks
as the workflow's verify job), so a tag that would fail is never pushed. By
hand it is `git tag -a v0.2.0 -m "v0.2.0" && git push origin v0.2.0`.

`prepare-release.sh` does, in one commit, everything PRs no longer do (so
they don't conflict with each other):

- folds every fragment in `changes/` (and anything left under
  **Unreleased**) into a `## [0.2.0] - date` section of `CHANGELOG.md`, and
  deletes the fragments; preview it first with `scripts/changelog.sh`;
- tightens the RATCHET values in `balance.toml` to what the content now
  achieves (`polsim balance --tighten`: only ever tighter, rounded to leave a
  little room, never past the target in the comment);
- records how the three test bots did in those same games in
  `site/data/bot-results.json` (`scripts/bot-results.sh`, needs `jq`), which
  the website's Test bots page and the release notes read;
- regenerates `docs/DECISION_TREE.md`;
- bumps the version in `Cargo.toml` / `Cargo.lock`;
- writes the release's save fixtures into `tests/fixtures/saves/v0.2.0/`: a
  mid-game save, a save during a hung parliament, a whole game's replay (with
  how it ended) and a settings file. From then on `check.sh` loads every
  release's fixtures in the current build
  (`crates/sim/tests/fixtures.rs`, and the settings tests in
  `crates/game/src/settings.rs`). A save must resume or be refused with a
  clear message (different content, or an older `SAVE_FORMAT`); a field
  changed without bumping `SAVE_FORMAT` (or a migration in
  `SaveGame::from_json`) fails the gate, as does a settings file that no
  longer parses. Bump the format only on purpose, and say so in the PR's
  changelog fragment, because players lose their saved game.

Watch it under **Actions → Release**. When it finishes, the release page is
`https://github.com/Earlyflash/TheWeightOfOfficeGame/releases/tag/v0.2.0`; send
testers that link.

### First release (v0.1.0)

`Cargo.toml` is already at `0.1.0`, so `prepare-release.sh 0.1.0` leaves the
version alone and does the other three steps. Same steps as above.

### If it fails

- **verify failed**: fix `Cargo.toml`/`CHANGELOG.md` in a PR, then move the
  tag: `git tag -d v0.2.0 && git push origin :refs/tags/v0.2.0`, retag the
  new merge commit and push it again.
- **build failed**: the gate broke on that commit; fix on `main` and retag
  as above. No release is created if any build fails.
- **Bad release already published**: roll it back (below), then publish a
  fixed patch version. Don't delete it or its tag.

## Rolling back a bad release

**Actions → Roll back a release → Run workflow**, with the bad tag (such as
`v0.0.8`) and, if you like, one sentence for testers on what is wrong. Tick
**dry run** first to see which release would become the latest. In under a
minute it:

1. makes the newest other good release "latest", so the website's download
   button and `/releases/latest` lead there straight away;
2. marks the bad release as a pre-release, with a warning and a link to the
   good one at the top of its notes.

It deletes nothing: the tag, the release and its files stay. Running it twice
is safe, and rolling back an older release leaves "latest" alone. With no
other good release it stops without changing anything. The same thing from a
terminal: `scripts/rollback-release.sh v0.0.8 --reason "It crashes on start."`

The website's page for the bad version says "Withdrawn" from the site's next
build (any push to `main` that touches its files). To show it at once, retry
the latest build in Cloudflare under **Workers & Pages → site → Deployments**.

Rolled back the wrong one? Untick **Set as a pre-release**, tick **Set as the
latest release** and delete the warning, on the release's Edit page.

## Release checklist

- [ ] The batch PR is merged into `main`, and the last soak was green (no
  **NOT SOAKED** warning).
- [ ] `scripts/changelog.sh` reads well: it is what testers will see.
- [ ] The tag's **Release builds** run is green, including the smoke tests.
- [ ] The release page has the Windows zip, the Linux tar.gz and
  `SHA256SUMS.txt`, and is marked **Latest**.
- [ ] The website's download button leads to it.
- [ ] Something badly wrong? [Roll it back](#rolling-back-a-bad-release),
  then fix it in a patch version.

## Unsigned binaries

Builds are not code-signed yet, so testers will see:

- **Windows**: SmartScreen "Windows protected your PC" on first run (click
  **More info → Run anyway**). The warning appears for every new version until
  the binary is signed with a code-signing certificate and has built up
  reputation. Some antivirus tools may flag unsigned executables too.
- **Linux**: no warning, but some file managers won't run a file without the
  executable bit, so testers should extract with `tar`, not a GUI tool that
  drops permissions, or `chmod +x leader`.

Code signing (an Authenticode certificate for Windows) is out of scope for
tester builds. Steam distribution does not require it.
