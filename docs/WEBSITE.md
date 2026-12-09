# The website

The game's home on the web (#264): `https://site.weight-of-office.workers.dev`
until Paul's own domain. A static site in `site/`, built with
[Zola](https://www.getzola.org/) (one binary, no Node toolchain), styled to
look like the game: its palette, pixel frames, brass nameplates, speech
bubbles and fonts.

## Pages

| Page | Source |
|---|---|
| Home | `site/templates/index.html`; the cast comes from `content/world.toml` |
| Testers | generated from `docs/TESTERS.md` |
| Privacy | generated from `docs/PRIVACY.md` |
| Features | `site/data/features.toml` (one card each), `site/content/features.md`, `site/templates/features.html` |
| Press kit | `site/content/press.md` and `site/templates/press.html` |
| 404 | `site/templates/404.html` |

Release history (#266) is a later step.

### Features

One framed card per `[[feature]]` in `site/data/features.toml`: title,
text, a screenshot from `docs/screenshots/`, alt text, an area (the page's
filter buttons, in file order) and the version it arrived in. Cards whose
version is the latest in `CHANGELOG.md` get a "New in vX.Y.Z" badge
(`build-site.sh` writes the latest version to the git-ignored
`site/data/release.toml`); `"unreleased"` cards say "Next release", and
`scripts/prepare-release.sh` stamps them with the new version. Screenshots
open in a lightbox (a native `<dialog>`: arrow keys step, Escape closes);
without JavaScript every card shows and each screenshot is a plain link.
`scripts/check-site-features.sh`, run by `check.sh` and the site build,
fails on a missing field or screenshot, an unknown version, or an area
split across the file. A PR that adds a visible feature adds its card.

## What is generated from where

Cloudflare's build machine can't build or run the game, so there are two
scripts:

- **`scripts/site-assets.sh`** needs the game. It writes, and you commit,
  `site/static/generated/`:
  - `palette.css` from `leader --export-palette css`: every colour of the
    standard, colour-blind and high-contrast palettes as CSS custom
    properties. The stylesheet (`site/sass/site.scss`) uses only these
    variables, never its own hex codes. A test in `crates/game`
    (`palette_css::site_palette_matches_the_game`) fails `check.sh` when
    `style.rs` changes and this file doesn't follow: run
    `scripts/site-assets.sh --palette` to update it.
  - `renders/*.png`: scenes drawn by the game. The empty office in each
    season by day and night (`leader --office-scene winter,night`), the
    title screen and the cabinet room. Headless boxes use `xvfb-run`
    automatically.

  Run it by hand after changing the palette or the scenery, and in the
  release commit next to the release screenshots (#263).
- **`scripts/build-site.sh`** is the Cloudflare build. It needs only bash,
  coreutils and zola. It copies the Markdown sources, the self-hosted fonts
  (`crates/game/assets/fonts/`, OFL), the minister portraits and
  `docs/screenshots/` into the site (these copies are git-ignored), zips the
  press kit, runs `zola build` into `site/public`, and then fails if any
  page or stylesheet names an outside URL other than GitHub links: the
  site makes no third-party requests.

## Previewing locally

Install zola 0.23.6, then:

```sh
scripts/build-site.sh --serve     # http://127.0.0.1:1111, rebuilds on save
# or a static copy for another server:
SITE_BASE_URL=http://localhost:8000 scripts/build-site.sh
(cd site/public && python3 -m http.server 8000)
```

## Rules for the site

- Colours only from `palette.css`. The Access box in the footer switches
  between the game's three palettes and the dyslexia-friendly font, like
  the game's Access options; the choice is kept in the browser's local
  storage, never a cookie.
- No third-party scripts, trackers, cookies, web fonts or CDNs.
  Cloudflare Web Analytics (cookieless) is off; Paul decides.
- Every image has alt text; keyboard focus is always visible; all motion
  (the hero window passing from day to night, the red box lid) stops under
  `prefers-reduced-motion`.
- Pixel art keeps `image-rendering: pixelated`.

## Hosting (Paul's setup, done 8 Dec 2026)

The site is a **Worker serving static assets** (Cloudflare no longer offers
new Pages projects on this account), deployed by **Workers Builds** from Git,
in the separate telemetry Cloudflare account (no payment method, no other
zones). GitHub never holds a Cloudflare token.

**Workers & Pages → site → Settings → Build:**

| Setting | Value |
|---|---|
| Worker name | `site` (must match `name` in `site/wrangler.toml`) |
| Build command | `bash scripts/build-site.sh` |
| Deploy command | `npx wrangler deploy --config site/wrangler.toml` |
| Root directory | `/` |
| Production branch | `main` |
| Build watch paths | include `site/*`, `docs/*`, `content/*`, `scripts/*`, `crates/game/assets/fonts/*`, `CHANGELOG.md` |

The build image has no zola, so `build-site.sh` downloads the pinned
version (its `ZOLA_VERSION` and checksum) when zola isn't installed. The
watch paths skip site builds for pushes that can't change the site.

`site/wrangler.toml` makes it an assets-only Worker (`[assets] directory =
"./public"`, relative to the config file), serves `404.html` for missing
pages, turns on `workers_dev` and turns metrics and observability off. After
the first deploy from `main`, check that **Domains & Routes** shows
workers.dev as *Enabled*.

If the build command, deploy command or watch paths ever change, update
this table and change the same values in the dashboard.

### Turning preview builds back on

Settings → Build → **Non-production branch builds**: enable them, so each PR
gets a preview URL. Leave them off until the site is live on `main`.

### A custom domain later

1. Add the domain to the same game-only Cloudflare account (Websites → Add a
   domain) and point its nameservers at Cloudflare.
2. Workers & Pages → site → Settings → **Domains & Routes** → Add → Custom
   domain, and enter it.
3. Change `base_url` in `site/config.toml` and the default in
   `scripts/build-site.sh` to the new address.
