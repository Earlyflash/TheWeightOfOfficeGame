# Telemetry

Opt-in telemetry for testers, and later for Steam players. This page is the
reference for the whole design. The work is tracked in #89:

- **#253, the backend:** a Cloudflare Worker in `telemetry/worker/`. It's
  live; see **Backend** below.
- **#254, the game's client:** in `crates/game/src/telemetry.rs`; see
  **Client** below.
- **#255, crash reports:** in `crates/game/src/crash.rs`; see **Crash
  reports** under **Client**.
- **#256, analysis:** `polsim telemetry`; see **Analysis** below.
- **#262, the dashboard:** a private live view in `telemetry/dashboard/`;
  see **Dashboard** below.
- **#290, the public page:** totals on the website; see **Public
  statistics** below.

## Design

### Why

Testers play release builds on their own machines, and we only hear what
they choose to tell us. Telemetry shows what they actually did:
- which options they pick, and which dilemmas they agonise over
- how their games end, and where they give up.

That gives balance and dilemma work real signals alongside the
`polsim balance` bots.

### Replays plus a few events

The sim is deterministic, so a **replay** (seed, content version and every
action, see `crates/sim/src/replay.rs`) rebuilds a whole game exactly. The
game uploads:

- **files:** the replay of each finished or abandoned game, plus the seconds
  spent on each decision, and crash logs if the player agreed to those;
- **small event rows** for a quick live view: sessions, game start and over,
  elections, crashes, and the settings in use.

Analysis (#256) replays the files on the content of the tag they were played
on. That means new questions can be answered from data we already hold,
without changing the game. `crates/sim` stays pure: telemetry lives in
`crates/game` (client) and `crates/polsim` (analysis).

### Consent (decided 8 Dec 2026)

- **Opt-in by explicit choice.** On first run, before the title menu, the
  player answers two separate questions:
  - "Share how I play?"
  - "Send crash reports?"

  Each has two equally prominent buttons, nothing pre-selected and no "ask
  me later". **Until both are answered, nothing is queued or sent.**
- **On-by-default (opt-out) was considered and rejected.** A pre-ticked or
  "unless you say no" choice isn't valid consent under UK GDPR / PECR and EU
  ePrivacy rules (*Planet49*), and it would cost players' trust. Get legal
  advice before ever revisiting this.
- **The consent card links to `docs/PRIVACY.md`** ("Exactly what we
  collect"), the player-facing page:
  - It is built into the game, so it always matches the build, and it's
    also online on GitHub.
  - It lists every event type and data field with an example and a reason,
    plus what we never collect, how long data is kept, and how to delete it.
  - **A test fails the build if the client can send a field the page
    doesn't list.** Any new telemetry field must be documented there first.
- **Players stay in control:** Options → Privacy changes the answers, shows
  the pending queue, resets the install ID, and deletes everything from the
  server.

### What is never collected

- names, accounts or email addresses;
- IP addresses (used only momentarily as the rate limiter's key, never
  stored);
- hardware IDs, file paths, times of day (dates only), other software, or
  anything the player types.

The install ID is random and resettable.

### Only release builds send

- **The endpoint and signing key are compiled in only by the release
  workflow,** from the `LEADER_TELEMETRY_URL` variable and the
  `LEADER_TELEMETRY_KEY` secret.
- **Local `cargo run` builds, CI, autoplay, screenshot and replay runs never
  send,** so development play never mixes with testers' data.
- **To test the client,** build with both set to a local Worker
  (`npm run dev`), never the live one.

### Cost and security in one paragraph

The backend runs on a **separate Cloudflare account** on the free plan, with
**no payment method**. Over its limits, requests fail rather than bill.
- **The repo and the binary are public, so the build key is obscure, not
  secret.** It keeps scanners out: unsigned requests get a bare `404`. It
  can be rotated, but it doesn't authenticate anyone.
- **The endpoint is write-only.** Deletes need the install's own secret.
- **Everything uploaded is treated as untrusted.**
- **Deploys use short-lived, least-privilege tokens** with no zone access,
  and GitHub holds no Cloudflare credentials.
- **For Steam,** uploads switch to Steam session tickets, which is real
  authentication.

Details are under **Security model** below.

## Backend

A Worker with one D1 database, which holds both the event rows and the
files. Everything runs on Cloudflare's free plan, with **no payment method
on the account**: at its limits (100,000 rows written a day, 500 MB per
database) requests fail, and nothing can be billed. 500 MB holds roughly
100,000 games' replays. If Steam ever outgrows it, files move to R2, which
needs a card, and that would be a deliberate decision. It
only accepts writes: **no endpoint returns stored data**. Reading happens
outside it: in the private dashboard (below), which only Paul's GitHub
account can sign in to, or with Cloudflare credentials only Paul holds.

| Request | What it does |
|---|---|
| `POST /v1/upload` | A batch of events and files. `202` with counts, `400` with a reason, `403` (install secret doesn't match), `429` (rate or daily limit) |
| `DELETE /v1/install/{install_id}` | Deletes every row and file of that install. Needs header `X-Install-Secret`. `204` whether or not there was anything (a wrong secret deletes nothing) |
| `GET /v1/health` | `200 {"ok":true,"schema_version":1}` |

Every request must be signed. Anything unsigned, wrongly signed, stale, over
256 KB or for an unknown path or method gets a **bare `404`**, the same as a
path that doesn't exist. Only signed requests ever see another status.

### Signing

```
X-Key-Id:    k2026a                      which build key
X-Timestamp: 1765152000                  unix seconds, within ±300 s of the Worker's clock
X-Signature: 81262a…                     lowercase hex HMAC-SHA256(key, canonical)

canonical = timestamp "\n" METHOD "\n" path "\n" hex(sha256(body))
```

The path excludes the query string, and the body is the exact bytes sent,
empty for GET and DELETE. The key is the UTF-8 bytes of the key string.
`telemetry/worker/test/vectors.json` has worked examples, computed
independently. The game's tests must match them too.

### Upload schema (version 1)

```json
{
  "schema_version": 1,
  "install_id": "0b6e4f1c-6a8e-4c1e-9d43-5b2f3a1c7e90",
  "install_secret": "<64 lowercase hex>",
  "game_version": "v0.0.4 (26a8736)",
  "events": [
    { "seq": 1, "type": "session_start", "date": "2026-12-08", "data": { "os": "linux" } },
    { "seq": 2, "type": "game_over", "date": "2026-12-08",
      "game_id": "6f1d2c3b-…", "data": { "cause": "treasury", "turn": 17 } }
  ],
  "files": [
    { "kind": "replay", "id": "6f1d2c3b-…", "body": "<replay JSON as a string>" },
    { "kind": "timing", "id": "6f1d2c3b-…", "body": "[12.5, 40, 3]" }
  ]
}
```

- **`install_id`** and **`install_secret`**: random, made by the game, and
  reset on request. The first upload claims the ID. After that, an upload or
  delete needs the same secret. The Worker stores only its SHA-256.
- **Events:**
  - `seq` is unique per install, so a retried batch is ignored, not
    duplicated.
  - `date` is the day only, never the time, and must fall between 400 days
    ago and 2 days ahead.
  - `type` is one of `session_start`, `session_end`, `game_start`,
    `election`, `game_over` or `crash`. The three game ones must name a
    `game_id`, the session ones must not, and `crash` may.
  - `data` is a flat object: at most 32 snake_case keys, each a string (up
    to 200 chars), number, boolean or null, and 4 KB in all.
- **Files:**
  - `kind` is `replay` (must look like a replay: `format`, `content_version`,
    `seed`, `actions`), `timing` (a JSON list of seconds, 0–900 each) or
    `crash_log` (text).
  - `id` is the game's ID for a replay or timing file, or a fresh ID for a
    crash log.
  - At most 128 KB each.
  - Uploading the same `kind` and `id` again replaces the file, so an
    abandoned game keeps its latest snapshot.
- **Limits per batch:** 200 events and 10 files, and never empty.
- **Limits per install per UTC day:** 500 events and 50 files.
- **Limit per IP:** 30 signed requests a minute.

### Storage

**D1 tables** (`telemetry/worker/migrations/`):

| Table | Holds |
|---|---|
| `installs` | Install ID, the secret's hash, first day |
| `events` | One row per event: `type`, `game_id`, `game_version`, the day received and the day reported, and `payload` (the `data` JSON) |
| `files` | One row per file: `kind`, `id`, `content_type`, `game_version`, the day uploaded, its size and `body` (the file's text). Uploading the same kind and ID again replaces the row |
| `daily_usage` | Counters for the daily caps, kept 7 days |
| `reports` | One row per uploaded `polsim telemetry report --json` (aggregates only, no install IDs): `created_day`, `json`. Written only by the dashboard |

**Retention:** a cron trigger runs daily at 03:17 UTC and deletes rows and
files older than 18 months.

**Not stored:**
- The IP address. It is used only as the rate limiter's key and is never
  stored or logged.
- User agent, times of day, or the install secret itself.
- Worker logs and observability are off in `wrangler.toml`.

### Security model

The repo is public, and so is the game binary, so **a key built into the
game is obscure, never secret.** Anyone determined enough can extract it.
The design assumes that.

| Threat | Defence |
|---|---|
| Reading collected data | Impossible through the ingest Worker: there's no read endpoint, and D1 has no public access. The dashboard shows it only after a GitHub sign-in as Paul's account, exports replay and timing files only to requests signed with the report key (the daily report), and answers everyone else with a bare `404`. |
| Scanners and drive-by spam | Signed requests only. Everything else gets a bare `404`, so the endpoint looks dead. |
| Replaying captured requests | The signature covers the body, method, path and a timestamp, and requests outside ±5 minutes are refused. |
| A leaked or abused key | Rotate it (below). Old builds stop sending, which is acceptable for tester builds. |
| Deleting or polluting another player's data | Install secrets: only the install's owner can upload as it or delete it. |
| A Cloudflare bill | Impossible: the account has no payment method, and the Workers and D1 free plans fail requests at their limits instead of billing. |
| Filling the database | Rate, size and per-install caps slow it down. At worst telemetry stops (`503`) until retention or a clean-up frees room; nothing else is affected. |
| Fake data skewing analysis | #256 treats every upload as untrusted: replays must replay exactly on the tagged content, and each install's weight is capped. |
| Leaked Cloudflare credentials | Least-privilege, short-lived deploy tokens, and no Cloudflare credentials in GitHub (below). |

For Steam (a later idea), uploads switch to Steam session tickets
(`GetAuthTicketForWebApi`), checked against the Steam Web API. That's real
authentication. The build key stays for tester builds only.

### Setting it up (Paul, once)

**Credentials:**
- **Never run `wrangler login`.** Its browser login grants broad,
  account-wide access, including every Worker, zone reads and more, and
  stores a long-lived refresh token on disk.
- **Best: a separate Cloudflare account for telemetry.** Sign up with a
  different email address, so the login itself can't reach the account with
  your DNS and other services. Nothing here needs a domain: the Worker runs
  on `*.workers.dev`.
- **Otherwise, or as well, use a custom API token**, created under My Profile
  → API Tokens → Create Token → Custom token. Make it as narrow as possible:
  - Permissions, all Account-level:
    - **Workers Scripts: Edit**
    - **D1: Edit**
    - **Account Settings: Read**
  - **No Zone permissions at all.** It can't see or change DNS.
  - Account Resources: **Include → only the telemetry account**.
  - Client IP Address Filtering: your current IP.
  - TTL: expires **tomorrow**. Make a new token for the next deploy. Check
    the summary page shows an end date: `tokens/verify` reports
    `expires_on`, which shouldn't be null.

  Even scoped like this, the token can edit *every* Worker, D1 database and
  database in that account. That's why a separate account is best.
- **Keep the token out of chats and the shell history.** Save it with an
  editor to `~/.config/weight-of-office/cf-token` (`chmod 600`) and pass it
  per command, as below.

**What exists now** (set up on 8 Dec 2026):

| | |
|---|---|
| Account | A separate Cloudflare account (its own email login), free plan, no payment method. Its account ID is on the dashboard and in Paul's notes, not here |
| Worker | `telemetry`, at **https://telemetry.weight-of-office.workers.dev** (`weight-of-office` is the account's workers.dev subdomain) |
| D1 | `weight-of-office-telemetry` (ID in `wrangler.toml`), Western Europe |
| Worker secret | `TELEMETRY_KEYS`, with key ID `k202612` |
| GitHub | secret `LEADER_TELEMETRY_KEY` (`id:key`) and variable `LEADER_TELEMETRY_URL`, both for release builds (#254) |

**Commands, from `telemetry/worker/`** (also how to redo it from scratch):

```sh
cf() { CLOUDFLARE_API_TOKEN="$(tr -d '[:space:]' < ~/.config/weight-of-office/cf-token)" \
       CLOUDFLARE_ACCOUNT_ID=<telemetry account id> \
       WRANGLER_SEND_METRICS=false npx wrangler "$@"; }

npm ci
cf d1 create weight-of-office-telemetry      # put the database_id into wrangler.toml
cf d1 migrations apply weight-of-office-telemetry --remote
# A new account needs a workers.dev subdomain once (or open Workers & Pages in the dashboard):
#   curl -X PUT -H "Authorization: Bearer $(cat ~/.config/weight-of-office/cf-token)" \
#     -H 'content-type: application/json' --data '{"subdomain":"weight-of-office"}' \
#     https://api.cloudflare.com/client/v4/accounts/<account id>/workers/subdomain
cf deploy                                     # prints the workers.dev URL

# The signing key, in one go: it is never shown and is gone when the shell
# ends. Neither Cloudflare nor GitHub gives a secret back, so to smoke-test
# again later, rotate in a new key the same way.
KEY="k$(date +%Y%m):$(openssl rand -base64 48 | tr -d '=+/\n' | cut -c1-40)"
printf '{"%s":"%s"}' "${KEY%%:*}" "${KEY#*:}" | cf secret put TELEMETRY_KEYS
printf '%s' "$KEY" | gh secret set LEADER_TELEMETRY_KEY
gh variable set LEADER_TELEMETRY_URL --body https://telemetry.weight-of-office.workers.dev
TELEMETRY_KEY="$KEY" npm run smoke -- https://telemetry.weight-of-office.workers.dev
unset KEY
```

Then, in the Cloudflare dashboard, delete the API token once it's set up.
Deploys are rare, and a new short-lived token is a minute's work. Don't add
a payment method to the account: without one, nothing can be billed.

Schema changes are new files in `migrations/`. Apply them with
`cf d1 migrations apply weight-of-office-telemetry --remote` before
deploying the Worker that needs them.

GitHub holds no Cloudflare credentials. CI only runs the Worker's tests
locally, in the required `gates (ubuntu-latest)` check, when `telemetry/`
changes.

### Rotating the signing key

1. Make a new key as above, with a new ID.
2. `cf secret put TELEMETRY_KEYS` with **both** the old and new IDs.
3. Set `LEADER_TELEMETRY_KEY` to the new key, and release.
4. Once old builds no longer matter, put `TELEMETRY_KEYS` back with only the
   new ID.

If a key is being abused, skip step 2's old ID: builds holding it stop
sending at once.

### Working on the Worker

```sh
cd telemetry/worker
npm ci
npm test            # vitest in the Workers runtime, with a local D1
npm run typecheck
```

`npm run dev` runs it locally. Put test keys in `.dev.vars` (git-ignored) as
`TELEMETRY_KEYS={"dev":"a-local-dev-key-0123456789"}`.

## Dashboard

A second Worker, `dashboard`, in the same telemetry account, in
`telemetry/dashboard/` (#262). It serves one private page: a live view of
what testers do, plus the latest report headlines from #256.

### Access

- **Sign in with GitHub.** A GitHub OAuth app; the Worker admits only the
  GitHub account whose numeric ID is `ALLOWED_GITHUB_ID` in `wrangler.toml`
  (Earlyflash, `17590628`). The ID, not the login, because a login can be
  renamed and taken by someone else. No OAuth scope is asked for, and the
  GitHub token is used once to ask "who is this?" and then dropped.
  - Cloudflare Access was the first choice, but Zero Trust's free plan asks
    for a payment method, and the telemetry account must never have one.
- **Session:** a signed cookie (`__Host-dash_session`, HMAC-SHA256 with the
  `SESSION_KEY` secret), `HttpOnly`, `Secure`, `SameSite=Strict`, for 12
  hours. Rotating `SESSION_KEY` signs everyone out.
- **Everything else is a bare `404`:** any path or method without a valid
  session, a failed or foreign sign-in, a forged or expired cookie. Only
  `/auth/login` (a redirect to GitHub) and `/auth/callback` answer without
  one, which is how sign-in starts.
- **The page is `noindex` and `no-store`**, with a strict
  `Content-Security-Policy` (no scripts at all) and no referrer.
- **Read-only.** D1 bindings can't be read-only, so every panel query goes
  through `src/readonly.ts`, which runs one `SELECT`/`WITH` statement and
  refuses any write keyword, `;` or comment. A test proves an `INSERT`
  through it fails, and the file export uses it too. The only write is
  storing a report.
- Every uploaded value is untrusted: JSON is read behind `json_valid`, and
  the page escapes everything it prints.

| Request | What it does |
|---|---|
| `GET /` | The dashboard. `?period=24h\|7d\|30d\|all` (default `7d`) and `?version=` (an exact `game_version`) |
| `GET /auth/login`, `/auth/callback`, `/auth/logout` | GitHub sign-in and sign-out |
| `POST /v1/report` | Store a report. Signed like the ingest Worker's requests (**Signing**), but with a report key from `REPORT_KEYS`, which never ships in the game. `201`, `400` if it isn't a JSON object, bare `404` if unsigned |
| `POST /v1/files` | Export replay and timing files for the daily report (#329), signed with the same report key. Body `{"since": "YYYY-MM-DD", "after": [day, install, kind, id]}` (`after` is the previous page's last row); answers up to 100 rows with their bodies, ordered by those four, through the read-only wrapper. `400` for a bad body, bare `404` if unsigned |

### The page

Server-rendered HTML with inline SVG charts, in the game's palette. It
needs no JavaScript and refreshes itself every 60 s. Periods are by the day
an event was received or a file uploaded (dates only, as stored).

| Panel | What it shows | From |
|---|---|---|
| Free plan headroom | Database size against 500 MB, and rows written today against 100,000, red from 80% | The size from D1's query metadata; rows estimated as 3 per event or file uploaded today (the row and its indexes), from `daily_usage` |
| Events per day | A chart of all events, and a table by type | `events` |
| Installs per day | Installs that sent anything, and installs whose first upload was that day | `events`, `installs` |
| Sessions | Started, ended, median minutes | `session_start`, `session_end.minutes` |
| How games end | Causes with the average and latest turn; elections won, lost and hung | `game_over`, `election` |
| Option pick rates | Each dilemma's picks and each option's share. Flags a dilemma where one option took every pick (5+ picks), or a lower-numbered option nobody picked. Options above the highest picked can't be seen: the dashboard doesn't know how many a dilemma has | `choose` actions in replay files, via SQLite `json_each` |
| Seconds per dilemma | Median and 90th percentile (nearest rank), most agonised over first | Timing file entry *i* belongs to replay action *i* |
| Abandoned games | Games with a replay snapshot but no `game_over`, median choices made, and the last dilemma chosen | `files`, `events` |
| Settings and accessibility | Sessions per value of palette, text size, dyslexic font, reduced motion, hidden stats, gamepad, timers, briefing, screen band and OS | `session_start` data |
| Crashes per version | Crash events and crash logs | `events`, `files` |
| Report headlines | The latest uploaded report: its `headlines` object if it has one, else its top-level values | `reports` |

The queries are in `telemetry/dashboard/src/queries.ts`; the tests check
each on a seeded three-game fixture whose numbers were worked out by hand.

### Setting it up (Paul, once)

1. **A GitHub OAuth app:** GitHub → Settings → Developer settings → OAuth
   Apps → New. Homepage `https://dashboard.weight-of-office.workers.dev`,
   callback `https://dashboard.weight-of-office.workers.dev/auth/callback`.
   Put its client ID in `GITHUB_CLIENT_ID` in `wrangler.toml` (it's
   public), and generate a client secret.
2. **The migration** for `reports`, then the Worker, with the same short-lived
   token and `cf` helper as above, from `telemetry/dashboard/`:

```sh
npm ci
cf d1 migrations apply weight-of-office-telemetry --remote
cf deploy
# Secrets, without echoing them:
cf secret put GITHUB_CLIENT_SECRET            # paste the OAuth app's secret
openssl rand -hex 32 | cf secret put SESSION_KEY
RKEY="r$(date +%Y%m):$(openssl rand -hex 24)"
printf '{"%s":"%s"}' "${RKEY%%:*}" "${RKEY#*:}" | cf secret put REPORT_KEYS
printf '%s' "$RKEY" > ~/.config/weight-of-office/report-key && chmod 600 ~/.config/weight-of-office/report-key
unset RKEY
```

3. **Check by hand:** sign in at the URL; then from a private window (or
   another GitHub account) `/` and `/auth/callback` should give a blank
   `404`.

Until the three secrets and the client ID are set, every request gets a
`404`.

### Uploading a report

```sh
cargo run --release -p polsim -- telemetry report telemetry-data --json > /tmp/report.json
REPORT_KEY="$(cat ~/.config/weight-of-office/report-key)" \
  node telemetry/dashboard/scripts/upload-report.mjs https://dashboard.weight-of-office.workers.dev /tmp/report.json
```

### Daily report

`.github/workflows/telemetry-report.yml` (#329) runs at 06:30 UTC every day,
and by hand from Actions → Telemetry report → Run workflow. On `main` it
builds `polsim`, then:

```sh
polsim telemetry pull --dashboard https://dashboard.weight-of-office.workers.dev --out "$RUNNER_TEMP/telemetry-data"
polsim telemetry report "$RUNNER_TEMP/telemetry-data" --json > "$RUNNER_TEMP/report.json"
node telemetry/dashboard/scripts/upload-report.mjs https://dashboard.weight-of-office.workers.dev "$RUNNER_TEMP/report.json"
```

- **One secret, `DASHBOARD_REPORT_KEY`:** the report key (`id:key`). It can
  only upload reports and read replay and timing files through the
  dashboard's `/v1/files`, so **no Cloudflare credential is kept in GitHub**.
  Without the secret the workflow skips with a notice.
- **Set it up (Paul, once):** deploy the dashboard with `/v1/files` (as in
  **Setting it up**, step 2: `cf deploy`; no new migration or secret), then
  `gh secret set DASHBOARD_REPORT_KEY < ~/.config/weight-of-office/report-key`.
- **Public logs:** the repo is public, so its Actions logs are too. The
  workflow prints only counts and the upload's status, never the report,
  the key or player data, and deletes the pulled files when it ends. Keep it
  that way: no `cat`, artifact upload or debug output of the data.
- **Rotating the report key** also means updating the secret.

### Public statistics

The website's Statistics page (`/statistics/`, #290) shows totals from
`site/data/play-stats.json`. The site never reads the database: only that
finished file reaches it, by pull request.

```sh
polsim telemetry public telemetry-data --out site/data/play-stats.json
```

The rules are in `crates/polsim/src/public_stats.rs`, and players are told
them in `docs/PRIVACY.md`, "On the game's website":

- **Whose games count:** those on a release whose `docs/PRIVACY.md` has that
  section (read from git at the game's version, so no new telemetry field).
  That release sets aside every earlier yes (`settings::SHARE_TERMS`), so a
  game shared from it was agreed to under the new wording. A game *started*
  on an older release can't slip in: a save only loads on the content it was
  started with, so releases whose content matches an older one don't count.
  A replay without a timing file came with a crash report, not from "Share
  how I play", and never counts.
- **Small groups:** every figure needs 10 games from 3 players. What is left
  out of a breakdown is lumped into "Other", which must be that big too, or it
  takes in the next smallest group. Unfinished games are a group like any
  other. A dilemma's least popular option shows only when all its options do.
- **Small changes:** the file is rewritten only when the number of games has
  moved by 10, so two versions of it never show what one game added.
- **Never shown:** anything on crashes, systems, settings, dates or seconds;
  secret briefings and secret options (spoilers).

**The weekly pull request** is a step of the Telemetry report workflow, on
Mondays. It runs only while both of these are in place (Paul set them up on
31 Dec 2026); set the variable to anything else to stop it:

1. GitHub → Settings → Developer settings → GitHub Apps → the release bot →
   Permissions → **Pull requests: Read and write**, save, then accept the new
   permission on the app's installation.
2. `gh variable set PUBLIC_STATS_PR --body true`

If the wording in `docs/PRIVACY.md` about sharing ever changes again, raise
`SHARE_TERMS` so that players are asked again.

### Working on the dashboard

```sh
cd telemetry/dashboard
npm ci
npm test            # vitest in the Workers runtime, with a local D1 from ../worker/migrations
npm run typecheck
```

For `npm run dev`, put test values in `.dev.vars` (git-ignored):
`GITHUB_CLIENT_SECRET`, `SESSION_KEY` (32+ characters) and `REPORT_KEYS`.
CI runs these tests in the gate whenever `telemetry/` changes.

## Client

The game's side, in `crates/game` (`src/telemetry.rs` and
`src/screens/privacy.rs`). The sim is untouched: everything is read from
`sim::Game` as it stands.

### Consent and controls

- **First run:** before the title menu, a card asks "Share how I play?"
  (**Share** / **Don't share**) and "Send crash reports?" (**Send** /
  **Don't send**). Nothing is picked or focused at first; arrows (or the
  d-pad) move between the buttons, Enter picks. **Continue** stays disabled
  until both are answered. The answers are `share_play` and `send_crashes`
  in `settings.toml`; a file without them (first run, or an older file)
  brings the card back. `share_terms` records which wording was agreed to: a
  yes to older wording is asked again, with only that question on the card.
- **"Exactly what we collect"** opens `docs/PRIVACY.md`, built in with
  `include_str!` and drawn as a page in the game's style, with **Open
  online** (the GitHub copy) and **Back**. Opened from the card, it can
  answer both questions too.
- **Options → Privacy:** the two toggles, the install ID, **Reset my ID**,
  **Delete my data** (signed `DELETE /v1/install/{id}`; the ID is reset
  once the server answers `204`), **What's sent** (the pending queue,
  pretty-printed) and the privacy page. Turning a toggle off deletes the
  queued items of that kind.
- Screenshots: `--consent [share,dont]` shows the card (with answers
  picked; `--consent again` for a player being asked again), `--privacy` the page, `--options privacy` the tab.

### Identity

- `install_id`: a random UUID v4; `install_secret`: 32 random bytes as 64
  hex digits. Both in `settings.toml`, made on first run, never from the
  hardware. The secret only ever appears in an upload body, never in the
  queue file, the "What's sent" view or logs (tests check this).
- **Game ID:** a random UUID per new game. It is kept beside the save in
  `telemetry-game.json` (with the game's seed and its decision timings), so
  a continued game keeps its ID without changing the sim's save format.
  Save slots 2 and 3 have their own, `telemetry-game-2.json` and
  `telemetry-game-3.json`.
- `seq` counts up per install. A session starts from the highest `seq` in
  the queue or `unix seconds × 1000`, whichever is larger, so seqs never
  repeat without storing a counter.

### Events

| Type | `data` keys | When |
|---|---|---|
| `session_start` | `os`, `screen`, `ui_scale`, `palette`, `reduced_motion`, `dyslexic_font`, `hidden_stats`, `briefed`, `timers`, `gamepad` | The first frame with sharing on |
| `session_end` | `minutes`, `decisions` | The window closes |
| `game_start` | `scenario`, `seed` (a string: u64 doesn't fit a JS number) | A new game |
| `election` | `turn`, `result` (`won`/`lost`/`hung`), `seats` | After each election |
| `game_over` | `cause` (`Ending::cause`), `turn`, `elections_won` | The game ends |

`telemetry::EVENTS` is the single list of types and keys. Queuing an event
with anything else is refused (and panics in debug builds), and a test
fails if `docs/PRIVACY.md` doesn't name every type, key and file kind.
`screen` is the monitor's width in physical pixels, in bands
(`under-1280`, `1280-1919`, `1920-2559`, `2560-3839`, `3840-up`).

### Files

- `replay`: `Game::to_replay()` as JSON. A game that leaves out painful
  subjects (#625) sends no `replay` or `timing`, and no replay with a crash:
  the replay would say which subjects the player skips.
- `timing`: seconds spent on each of the replay's actions, one number per
  action, to 0.1 s. The clock runs only while a game screen shows, the
  window is focused and the pause menu is shut, and stops at 900.
- Both are queued when a game ends, and as a snapshot when the window closes
  mid-game. A queued file of the same kind and ID is replaced.

### Crash reports

They answer to "Send crash reports?" alone, so they go with "Share how I
play" off, replay included: rebuilding the game is how a crash is
reproduced. The consent card and `docs/PRIVACY.md` say so.

- **On a panic**, the hook (#64) writes `crash-<time>.log`, then
  `crash-<time>.json` beside it (`seed`, `turn`, the panic's first line and
  the game's replay so far, which `crash::note_game` refreshes after each
  decision), then the `last-crash.txt` marker.
- **On the next launch** (and whenever "Send crash reports" is turned on),
  if the marker names a log that `crash-sent.txt` doesn't, it queues:
  - a `crash` event: `turn` (null with no game in play) and `panic`, the
    panic's first line, scrubbed and cut to 200 characters. Its `game_id`
    is the game's telemetry ID (from the `telemetry-game` file whose
    seed matches, otherwise a fresh one), or none with no game in play. The
    build is the upload's `game_version`;
  - a `crash_log` file with a fresh ID: the log without its `Time:` line,
    scrubbed and cut to 120 KB;
  - the `replay` file under the game's ID, if a game was in play.

  Then `crash-sent.txt` names the log, so it goes once. These items are
  marked as crash items in the queue, so turning crash reports off deletes
  them and turning sharing off doesn't.
- **Scrubbing** (`crash::scrub`): this machine's home folder (`HOME` or
  `USERPROFILE`) and any `/home/<name>`, `/Users/<name>` or
  `X:\Users\<name>` (either slash, any case) become `~`, and the user name
  (`USER` or `USERNAME`, 3+ characters) becomes `~` wherever it stands as a
  word.
- The title screen's "The game crashed last time" note adds "A crash report
  is being sent" once one is queued.
- To try it: `leader --crash`, then launch again (a release build with
  crash reports on); the item shows in **What's sent**.

### Queue and sending

- `telemetry-queue.jsonl` in the save folder, one item per line, capped at
  2 MB (oldest dropped first). Each item records the build that queued it;
  a batch holds one build's items (at most 200 events and 10 files).
- A background thread sends at session start, on game over and every 10
  minutes. After a failure it retries after 30 s, doubling up to 10 minutes.
  `202` and `400` take the batch off the queue (a `400` would never
  succeed); anything else leaves it for later. It never blocks a frame.
- `ureq` with rustls and webpki roots; `https://` only (plain `http://` is
  allowed to `127.0.0.1` and `localhost`, for a local Worker and tests); no
  redirects.
- **Only release builds send.** The endpoint is
  `option_env!("LEADER_TELEMETRY_URL")` and the key
  `option_env!("LEADER_TELEMETRY_KEY")` (`id:key`), which `release.yml`
  passes from the repo variable and secret to the packaging step only.
  Without both, or in autoplay, screenshot or replay runs, nothing is queued
  or sent. The key is stored as masked bytes, not as one plain string. That
  only keeps it out of `strings`; it isn't secret.
- **To try it locally:** run the Worker (`npm run dev`), then build the
  game with `LEADER_TELEMETRY_URL=http://127.0.0.1:8787` and
  `LEADER_TELEMETRY_KEY=dev:a-local-dev-key-0123456789`.
- **Tests** (`cargo test -p game telemetry`) use a local mock server: the
  signature vectors in `telemetry/worker/test/vectors.json`, nothing sent
  without consent or with both answers "no", the upload's shape and a fixed
  serialisation, offline queuing and resending, the cap, toggles emptying
  the queue, delete, and keeping secrets out of the queue and the view; a
  crash reported once with its replay and no home folder, and nothing with
  crash reports off. `cargo test -p game crash` covers scrubbing.

## Analysis

`polsim telemetry` (#256) turns uploaded replays into a report. It runs
every day in GitHub Actions (**Daily report**, below), and by hand on Paul's
machine when he wants the full Markdown report.

### Pulling

```sh
export TELEMETRY_ACCOUNT_ID=<telemetry account id>   # from the dashboard
export TELEMETRY_D1_ID=cdc96f02-5a23-4891-b119-50ec8e5e1648
cargo run --release -p polsim -- telemetry pull --since 2026-12-01 --out telemetry-data
```

- **The token:** a Cloudflare API token with **only Account → D1 → Read**,
  on the telemetry account, limited to your IP, with a short TTL. Put it in
  `~/.config/weight-of-office/cf-read-token` (or `TELEMETRY_D1_TOKEN`).
  `polsim` never prints it. Delete the token when you're done.
- `pull` reads the `files` table through D1's HTTP query API with bound
  parameters only, paging by `(uploaded_day, install_id, kind, id)`. It
  skips files it already has from the same upload day, so a re-run only
  fetches what's new or replaced.
- **Layout:** one folder per install, and per game `<game_id>.replay.json`
  and `<game_id>.timing.json`, each with a `.meta.json` holding its
  `game_version` and `uploaded_day`. Names are built from validated UUIDs
  only; rows with anything else are skipped. `telemetry-data/` is
  gitignored: it is players' data, never commit it.

### Reporting

```sh
cargo run --release -p polsim -- telemetry report telemetry-data > report.md
cargo run --release -p polsim -- telemetry report telemetry-data --json   # for the dashboard (#262): it shows `headlines`
cargo run --release -p polsim -- telemetry report --sample 50             # no real data needed
```

- **Every game is replayed** with `Replay::start` / `apply`. A replay of
  today's content uses it directly. Otherwise the report takes the commit
  hash, then the tag, from the file's `game_version` (for example
  `v0.0.5 (26a8736)`), extracts that ref's `content/` with `git archive`, and
  replays on it. Run it in a clone with full history and tags.
- **Nothing is guessed.** A replay that doesn't parse, whose content can't
  be found, or that diverges is counted under **dropped**, by reason.
- **Each install counts at most 50 games** (`MAX_GAMES_PER_INSTALL`), so
  one heavy or hostile tester can't skew the numbers.
- **Sections:** coverage (games, installs, content versions, dropped); how
  games end next to the greedy and random bots on today's content
  (`--bot-runs`, default 300); pick rate per dilemma option, flagging
  options players never pick but the greedy bot does, or always pick when
  the bot doesn't (from 5 decisions); median and 90th-percentile seconds
  per decision (the agonised-over list); the turn abandoned games stopped
  at; and the mean `lean` of players' choices per term.
- Options are matched to the bots by label, so a renamed option shows no
  bot share.
- The report is deterministic for a given folder: sorted output, fixed bot
  seeds, no clock.
- `polsim telemetry sample --games N --out DIR` writes bot-played games in
  the pull layout. The tests use it, with a corrupt replay and a game from
  an older tag.
