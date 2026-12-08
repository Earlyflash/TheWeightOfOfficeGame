# Telemetry

Opt-in telemetry for testers, and later for Steam players. The overall plan
is #89:

- **#253, the backend:** a Cloudflare Worker in `telemetry/worker/`. This
  document's first half.
- **#254 and #255, the game's client:** not built yet. Its sections land
  with them.
- **#256, analysis:** `polsim telemetry`.

Nothing is collected unless the player opts in, and both choices are off by
default.

## Backend

A Worker with one D1 database (event rows) and one R2 bucket (files). It
only accepts writes: **no endpoint returns stored data**. Reading happens
outside the Worker, with Cloudflare credentials only Paul holds.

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
| `files` | An index of R2 objects, used for pulling, deleting and retention |
| `daily_usage` | Counters for the daily caps, kept 7 days |

**R2 keys:** `{kind}/{install_id}/{id}.json` (or `.log` for crash logs), with
the game version in the object's metadata.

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
| Reading collected data | Impossible through the Worker: there's no read endpoint, and the R2 bucket has no public access. |
| Scanners and drive-by spam | Signed requests only. Everything else gets a bare `404`, so the endpoint looks dead. |
| Replaying captured requests | The signature covers the body, method, path and a timestamp, and requests outside ±5 minutes are refused. |
| A leaked or abused key | Rotate it (below). Old builds stop sending, which is acceptable for tester builds. |
| Deleting or polluting another player's data | Install secrets: only the install's owner can upload as it or delete it. |
| A Cloudflare bill or outage | The Workers free plan fails requests over its daily limit instead of billing. Rate and size limits also apply. |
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
    - **Workers R2 Storage: Edit**
    - **Account Settings: Read**
  - **No Zone permissions at all.** It can't see or change DNS.
  - Account Resources: **Include → only the telemetry account**.
  - Client IP Address Filtering: your current IP.
  - TTL: expires **tomorrow**. Make a new token for the next deploy.

  Even scoped like this, the token can edit *every* Worker, D1 database and
  R2 bucket in that account. That's why a separate account is best.
- **Keep the token out of chats and the shell history.** Save it with an
  editor to `~/.config/weight-of-office/cf-token` (`chmod 600`) and pass it
  per command, as below.

**Commands, from `telemetry/worker/`:**

```sh
cf() { CLOUDFLARE_API_TOKEN="$(cat ~/.config/weight-of-office/cf-token)" \
       CLOUDFLARE_ACCOUNT_ID=<telemetry account id> npx wrangler "$@"; }

npm ci
cf d1 create weight-of-office-telemetry      # put the database_id into wrangler.toml
cf r2 bucket create weight-of-office-telemetry
cf d1 migrations apply weight-of-office-telemetry --remote

# A signing key: shown once, goes to two places, then is cleared.
KEY="k$(date +%Y%m):$(openssl rand -base64 32 | tr -d '=+/' | cut -c1-40)"
printf '{"%s":"%s"}' "${KEY%%:*}" "${KEY#*:}" | cf secret put TELEMETRY_KEYS
printf '%s' "$KEY" | gh secret set LEADER_TELEMETRY_KEY
cf deploy                                     # prints the workers.dev URL
gh variable set LEADER_TELEMETRY_URL --body https://<worker>.workers.dev
TELEMETRY_KEY="$KEY" npm run smoke -- https://<worker>.workers.dev
unset KEY
```

Then, in the Cloudflare dashboard:
- check the R2 bucket's Settings shows **Public access: Disabled**, with no
  custom domain;
- once it's set up, delete the API token: deploys are rare, and a new
  short-lived token is a minute's work.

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
npm test            # vitest in the Workers runtime, with local D1 and R2
npm run typecheck
```

`npm run dev` runs it locally. Put test keys in `.dev.vars` (git-ignored) as
`TELEMETRY_KEYS={"dev":"a-local-dev-key-0123456789"}`.
