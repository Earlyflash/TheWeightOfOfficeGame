//! `polsim telemetry`: learn from players' uploaded games (#256).
//!
//! - `pull` downloads replay and timing files from the telemetry D1
//!   database into a local folder: with a Cloudflare read token on Paul's
//!   machine, or with `--dashboard` and the report key (the daily workflow,
//!   #329).
//! - `report` replays every game in such a folder, each on the content it
//!   was played on, and writes a Markdown (or JSON) report next to the
//!   balance bots' numbers.
//! - `public` writes the few totals the website shows (#290); its rules are
//!   in `public_stats.rs`.
//! - `sample` writes a folder of bot-played games in the same layout, so
//!   the report works and is tested without real data.
//!
//! Folder layout, one folder per install:
//!
//! ```text
//! DIR/<install_id>/<game_id>.replay.json        the replay
//! DIR/<install_id>/<game_id>.replay.meta.json   {"game_version", "uploaded_day"}
//! DIR/<install_id>/<game_id>.timing.json        seconds per action
//! DIR/<install_id>/<game_id>.timing.meta.json
//! ```
//!
//! Everything in the folder came from players, so it is untrusted: names
//! are built from validated UUIDs only, a game version only ever becomes a
//! strictly parsed tag or commit hash, and anything that doesn't parse or
//! replay exactly is counted as dropped, never guessed at.
//!
//! The report is deterministic for a given folder: sorted maps, fixed bot
//! seeds and no clock.

use serde::Serialize;
use sim::balance::{self, Policy};
use sim::rng::Rng;
use sim::{Action, Content, Game, Replay, ReplayError};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::sync::Arc;

/// At most this many games count from one install, so one heavy (or
/// hostile) tester can't outweigh everyone else.
pub const MAX_GAMES_PER_INSTALL: usize = 50;
/// A dilemma needs this many player decisions before its options are
/// flagged as never or always picked.
const MIN_DECISIONS_TO_FLAG: u64 = 5;
const FILE_KINDS: [&str; 2] = ["replay", "timing"];

#[derive(clap::Subcommand)]
pub enum TelemetryCmd {
    /// Download replay and timing files from the telemetry database.
    ///
    /// Needs a Cloudflare API token with only Account → D1 → Read, in
    /// ~/.config/weight-of-office/cf-read-token or TELEMETRY_D1_TOKEN, and
    /// the IDs in TELEMETRY_ACCOUNT_ID and TELEMETRY_D1_ID. With
    /// --dashboard it reads through the dashboard instead, signed with the
    /// report key in REPORT_KEY (`id:key`).
    Pull {
        /// First upload day to fetch (YYYY-MM-DD).
        #[arg(long, default_value = "2026-01-01")]
        since: String,
        #[arg(long, default_value = "telemetry-data")]
        out: PathBuf,
        /// Read through the dashboard's /v1/files (an https URL) instead of D1.
        #[arg(long)]
        dashboard: Option<String>,
    },
    /// Replay every game in a folder and report on them.
    Report {
        /// A folder from `pull` (or `sample`).
        dir: Option<PathBuf>,
        /// Print JSON instead of Markdown.
        #[arg(long)]
        json: bool,
        /// Report on N bot-played games instead of a folder.
        #[arg(long)]
        sample: Option<u64>,
        /// Games per balance bot to compare against.
        #[arg(long, default_value_t = 300)]
        bot_runs: u64,
    },
    /// Write the totals the website shows (see `public_stats`): only games
    /// whose players agreed to it, with small groups hidden. Prints whether
    /// the file changed, and nothing about the games.
    Public {
        /// A folder from `pull`.
        dir: PathBuf,
        #[arg(long, default_value = "site/data/play-stats.json")]
        out: PathBuf,
    },
    /// Write a folder of N bot-played games in `pull`'s layout.
    Sample {
        #[arg(long, default_value_t = 20)]
        games: u64,
        #[arg(long, default_value_t = 1)]
        seed: u64,
        #[arg(long)]
        out: PathBuf,
    },
}

pub fn run(content: Arc<Content>, cmd: TelemetryCmd) -> ExitCode {
    match cmd {
        TelemetryCmd::Pull {
            since,
            out,
            dashboard,
        } => match pull(&since, &out, dashboard.as_deref()) {
            Ok(n) => {
                eprintln!("{n} new or updated files in {}", out.display());
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("error: {e}");
                ExitCode::FAILURE
            }
        },
        TelemetryCmd::Public { dir, out } => {
            let result = crate::public_stats::from_folder(&content, &dir)
                .and_then(|s| crate::public_stats::write(&s, &out));
            match result {
                Ok(true) => {
                    println!("changed");
                    ExitCode::SUCCESS
                }
                Ok(false) => {
                    println!("unchanged");
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        TelemetryCmd::Sample { games, seed, out } => {
            match write_sample(&content, games, seed, &out) {
                Ok(()) => ExitCode::SUCCESS,
                Err(e) => {
                    eprintln!("error: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        TelemetryCmd::Report {
            dir,
            json,
            sample,
            bot_runs,
        } => {
            let (dir, temp) = match (dir, sample) {
                (_, Some(n)) => {
                    let d = std::env::temp_dir()
                        .join(format!("polsim-telemetry-sample-{}", std::process::id()));
                    let _ = std::fs::remove_dir_all(&d);
                    if let Err(e) = write_sample(&content, n, 1, &d) {
                        eprintln!("error: {e}");
                        return ExitCode::FAILURE;
                    }
                    (d, true)
                }
                (Some(d), None) => (d, false),
                (None, None) => {
                    eprintln!("error: give a folder from `polsim telemetry pull`, or --sample N");
                    return ExitCode::from(2);
                }
            };
            let result = report(&content, &dir, bot_runs);
            if temp {
                let _ = std::fs::remove_dir_all(&dir);
            }
            match result {
                Ok(r) => {
                    if json {
                        println!(
                            "{}",
                            serde_json::to_string_pretty(&r).expect("report serialises")
                        );
                    } else {
                        print!("{}", markdown(&r));
                    }
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    ExitCode::FAILURE
                }
            }
        }
    }
}

// ---------------------------------------------------------------- checks

/// A lowercase UUID, the only shape an install or game ID may have.
pub fn is_uuid(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 36
        && b.iter().enumerate().all(|(i, c)| match i {
            8 | 13 | 18 | 23 => *c == b'-',
            _ => c.is_ascii_digit() || (b'a'..=b'f').contains(c),
        })
}

fn is_day(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 10
        && b.iter().enumerate().all(|(i, c)| match i {
            4 | 7 => *c == b'-',
            _ => c.is_ascii_digit(),
        })
}

/// The git refs a game version like `v0.0.5 (26a8736)` names: its commit,
/// then its tag. Anything else in the (untrusted) text is ignored.
pub fn git_refs(game_version: &str) -> Vec<String> {
    let mut refs = Vec::new();
    if let Some(open) = game_version.find('(')
        && let Some(close) = game_version[open..].find(')')
    {
        let hash = &game_version[open + 1..open + close];
        if (7..=40).contains(&hash.len())
            && hash
                .bytes()
                .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
        {
            refs.push(hash.to_string());
        }
    }
    if let Some(tag) = game_version.split_whitespace().next() {
        let parts: Vec<&str> = tag.trim_start_matches('v').split('.').collect();
        if tag.starts_with('v')
            && parts.len() == 3
            && parts
                .iter()
                .all(|p| !p.is_empty() && p.len() <= 5 && p.bytes().all(|c| c.is_ascii_digit()))
        {
            refs.push(tag.to_string());
        }
    }
    refs
}

// ------------------------------------------------------------------ pull

#[derive(serde::Deserialize, Serialize)]
struct FileMeta {
    game_version: String,
    uploaded_day: String,
}

fn http_agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .max_redirects(0)
        .https_only(true)
        .http_status_as_error(false)
        .timeout_global(Some(std::time::Duration::from_secs(60)))
        .build()
        .into()
}

type Row = serde_json::Map<String, serde_json::Value>;

/// Where `pull` reads from.
enum Source {
    D1(D1),
    Dashboard(Dashboard),
}

impl Source {
    fn from_env(dashboard: Option<&str>) -> Result<Source, String> {
        let env = |k: &str| std::env::var(k).map_err(|_| format!("{k} is not set"));
        if let Some(url) = dashboard {
            if !url.starts_with("https://") {
                return Err("--dashboard must be an https:// URL".into());
            }
            let key = env("REPORT_KEY")?;
            let (id, key) = key
                .trim()
                .split_once(':')
                .ok_or("REPORT_KEY must be `id:key`")?;
            return Ok(Source::Dashboard(Dashboard {
                agent: http_agent(),
                url: format!("{}{FILES_PATH}", url.trim_end_matches('/')),
                key_id: id.to_string(),
                key: key.to_string(),
            }));
        }
        let account = env("TELEMETRY_ACCOUNT_ID")?;
        let db = env("TELEMETRY_D1_ID")?;
        for (name, id) in [("TELEMETRY_ACCOUNT_ID", &account), ("TELEMETRY_D1_ID", &db)] {
            if id.is_empty() || !id.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-') {
                return Err(format!("{name} doesn't look like a Cloudflare ID"));
            }
        }
        let token = match std::env::var("TELEMETRY_D1_TOKEN") {
            Ok(t) => t,
            Err(_) => {
                let home = std::env::var("HOME")
                    .or_else(|_| std::env::var("USERPROFILE"))
                    .map_err(|_| "no home folder for the token file".to_string())?;
                let path = Path::new(&home).join(".config/weight-of-office/cf-read-token");
                std::fs::read_to_string(&path)
                    .map_err(|_| format!("no token in TELEMETRY_D1_TOKEN or {}", path.display()))?
            }
        };
        Ok(Source::D1(D1 {
            agent: http_agent(),
            url: format!(
                "https://api.cloudflare.com/client/v4/accounts/{account}/d1/database/{db}/query"
            ),
            token: token.trim().to_string(),
        }))
    }

    /// The next page of file rows after `cursor` (day, install, kind, id).
    fn page(&self, since: &str, cursor: &[serde_json::Value]) -> Result<Vec<Row>, String> {
        match self {
            Source::D1(d1) => d1.query(
                "SELECT install_id, kind, id, game_version, uploaded_day FROM files \
                 WHERE kind IN ('replay', 'timing') AND uploaded_day >= ?1 \
                 AND (uploaded_day, install_id, kind, id) > (?2, ?3, ?4, ?5) \
                 ORDER BY uploaded_day, install_id, kind, id LIMIT 500",
                std::iter::once(since.into())
                    .chain(cursor.iter().cloned())
                    .collect(),
            ),
            Source::Dashboard(d) => d.page(since, cursor),
        }
    }

    /// A row's file body: the dashboard sends it with the row, D1 is asked.
    fn body(
        &self,
        row: &Row,
        install: &str,
        kind: &str,
        id: &str,
    ) -> Result<Option<String>, String> {
        match self {
            Source::Dashboard(_) => Ok(row.get("body").and_then(|b| b.as_str()).map(String::from)),
            Source::D1(d1) => Ok(d1
                .query(
                    "SELECT body FROM files WHERE install_id = ?1 AND kind = ?2 AND id = ?3",
                    vec![install.into(), kind.into(), id.into()],
                )?
                .first()
                .and_then(|r| r.get("body"))
                .and_then(|b| b.as_str())
                .map(String::from)),
        }
    }
}

fn pull(since: &str, out: &Path, dashboard: Option<&str>) -> Result<usize, String> {
    if !is_day(since) {
        return Err(format!("--since must be YYYY-MM-DD, not `{since}`"));
    }
    let source = Source::from_env(dashboard)?;

    let mut fetched = 0;
    let mut skipped_bad = 0;
    let mut cursor: Vec<serde_json::Value> = vec!["".into(), "".into(), "".into(), "".into()];
    loop {
        let rows = source.page(since, &cursor)?;
        let Some(last) = rows.last() else { break };
        cursor = ["uploaded_day", "install_id", "kind", "id"]
            .iter()
            .map(|k| last.get(*k).cloned().unwrap_or_default())
            .collect();
        for row in &rows {
            let field = |k: &str| row.get(k).and_then(|v| v.as_str()).unwrap_or("");
            let (install, kind, id, day) = (
                field("install_id"),
                field("kind"),
                field("id"),
                field("uploaded_day"),
            );
            if !is_uuid(install) || !is_uuid(id) || !FILE_KINDS.contains(&kind) || !is_day(day) {
                skipped_bad += 1;
                continue;
            }
            let folder = out.join(install);
            let meta_path = folder.join(format!("{id}.{kind}.meta.json"));
            let have = std::fs::read_to_string(&meta_path)
                .ok()
                .and_then(|t| serde_json::from_str::<FileMeta>(&t).ok());
            if have.is_some_and(|m| m.uploaded_day == day) {
                continue;
            }
            let Some(body) = source.body(row, install, kind, id)? else {
                skipped_bad += 1;
                continue;
            };
            std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
            std::fs::write(folder.join(format!("{id}.{kind}.json")), body)
                .map_err(|e| e.to_string())?;
            let meta = FileMeta {
                game_version: field("game_version").chars().take(100).collect(),
                uploaded_day: day.to_string(),
            };
            std::fs::write(&meta_path, serde_json::to_string(&meta).expect("meta"))
                .map_err(|e| e.to_string())?;
            fetched += 1;
        }
    }
    if skipped_bad > 0 {
        eprintln!("skipped {skipped_bad} rows with unexpected IDs, kinds or days");
    }
    Ok(fetched)
}

/// Read the response body (up to 64 MB) and fail on anything but 200.
fn read_ok(
    resp: Result<ureq::http::Response<ureq::Body>, ureq::Error>,
    what: &str,
) -> Result<String, String> {
    let mut resp = resp.map_err(|e| format!("{what} request failed: {e}"))?;
    let status = resp.status().as_u16();
    let text = resp
        .body_mut()
        .with_config()
        .limit(64 * 1024 * 1024)
        .read_to_string()
        .map_err(|e| format!("{what} response: {e}"))?;
    if status != 200 {
        // Neither Cloudflare's error JSON nor the dashboard's echoes a credential.
        return Err(format!(
            "{what} answered {status}: {}",
            text.chars().take(300).collect::<String>()
        ));
    }
    Ok(text)
}

struct D1 {
    agent: ureq::Agent,
    url: String,
    token: String,
}

impl D1 {
    /// One query with bound parameters; the rows as JSON objects.
    fn query(&self, sql: &str, params: Vec<serde_json::Value>) -> Result<Vec<Row>, String> {
        let body = serde_json::json!({ "sql": sql, "params": params }).to_string();
        let resp = self
            .agent
            .post(&self.url)
            .header("Authorization", format!("Bearer {}", self.token))
            .header("Content-Type", "application/json")
            .send(body.as_bytes());
        let text = read_ok(resp, "D1")?;
        let v: serde_json::Value =
            serde_json::from_str(&text).map_err(|e| format!("D1 response: {e}"))?;
        Ok(v["result"][0]["results"]
            .as_array()
            .map(|rows| rows.iter().filter_map(|r| r.as_object().cloned()).collect())
            .unwrap_or_default())
    }
}

/// The dashboard's signed file export (telemetry/dashboard/src/files.ts).
const FILES_PATH: &str = "/v1/files";

struct Dashboard {
    agent: ureq::Agent,
    url: String,
    key_id: String,
    key: String,
}

impl Dashboard {
    fn page(&self, since: &str, cursor: &[serde_json::Value]) -> Result<Vec<Row>, String> {
        let body = serde_json::json!({ "since": since, "after": cursor }).to_string();
        let ts = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|e| e.to_string())?
            .as_secs();
        let path = url_path(&self.url);
        let resp = self
            .agent
            .post(&self.url)
            .header("Content-Type", "application/json")
            .header("x-key-id", &self.key_id)
            .header("x-timestamp", ts.to_string())
            .header(
                "x-signature",
                sign(&self.key, ts, "POST", &path, body.as_bytes()),
            )
            .send(body.as_bytes());
        let text = read_ok(resp, "dashboard")?;
        let v: serde_json::Value =
            serde_json::from_str(&text).map_err(|e| format!("dashboard response: {e}"))?;
        Ok(v["rows"]
            .as_array()
            .map(|rows| rows.iter().filter_map(|r| r.as_object().cloned()).collect())
            .unwrap_or_default())
    }
}

/// The path part of an https URL, as signed.
fn url_path(url: &str) -> String {
    let after = url.split_once("://").map(|(_, r)| r).unwrap_or("");
    after
        .find('/')
        .map(|i| &after[i..])
        .unwrap_or("/")
        .to_string()
}

/// `hex(HMAC-SHA256(key, timestamp \n METHOD \n path \n hex(sha256(body))))`,
/// as docs/TELEMETRY.md ("Signing") defines it; the same as the game's.
pub fn sign(key: &str, timestamp: u64, method: &str, path: &str, body: &[u8]) -> String {
    use hmac::{KeyInit, Mac};
    use sha2::{Digest, Sha256};
    let hex = |b: &[u8]| b.iter().map(|x| format!("{x:02x}")).collect::<String>();
    let canonical = format!(
        "{timestamp}\n{method}\n{path}\n{}",
        hex(&Sha256::digest(body))
    );
    let mut mac =
        hmac::Hmac::<Sha256>::new_from_slice(key.as_bytes()).expect("HMAC takes any key length");
    mac.update(canonical.as_bytes());
    hex(&mac.finalize().into_bytes())
}

// ---------------------------------------------------------------- sample

fn fake_uuid(rng: &mut Rng) -> String {
    let a = rng.next_u64();
    let b = rng.next_u64();
    format!(
        "{:08x}-{:04x}-4{:03x}-{:04x}-{:012x}",
        a >> 32,
        (a >> 16) & 0xffff,
        a & 0xfff,
        0x8000 | ((b >> 48) & 0x3fff),
        b & 0xffff_ffff_ffff
    )
}

/// N bot-played games in `pull`'s layout: three installs, random choices,
/// and about one game in five abandoned part-way.
pub fn write_sample(
    content: &Arc<Content>,
    games: u64,
    seed: u64,
    out: &Path,
) -> Result<(), String> {
    let mut rng = Rng::new(seed ^ 0x7e1e_3e7a);
    let installs: Vec<String> = (0..3).map(|_| fake_uuid(&mut rng)).collect();
    let guard = content.total_turns() as usize * 4 + 16;
    for _ in 0..games {
        let install = &installs[rng.below(installs.len() as u64) as usize];
        let id = fake_uuid(&mut rng);
        let mut game = Game::new(Arc::clone(content), rng.next_u64());
        let stop_after = if rng.below(5) == 0 {
            1 + rng.below(content.total_turns().max(2) as u64) as usize
        } else {
            guard
        };
        for _ in 0..stop_after.min(guard) {
            if game.is_over() {
                break;
            }
            if game.forming_government().is_some() {
                if game.form_government(game.default_government()).is_err() {
                    break;
                }
                continue;
            }
            let opts: Vec<usize> = game.available_options().iter().map(|(i, _)| *i).collect();
            if opts.is_empty() {
                break;
            }
            let pick = opts[rng.below(opts.len() as u64) as usize];
            if game.choose(pick).is_err() {
                break;
            }
        }
        let replay = game
            .to_replay()
            .ok_or_else(|| "a sample game can't be replayed".to_string())?;
        let timings: Vec<f64> = replay
            .actions
            .iter()
            .map(|_| (5 + rng.below(1200)) as f64 / 10.0)
            .collect();
        let folder = out.join(install);
        std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        let meta = serde_json::to_string(&FileMeta {
            game_version: "sample".into(),
            uploaded_day: "2026-01-01".into(),
        })
        .expect("meta");
        for (kind, body) in [
            ("replay", replay.to_json()),
            ("timing", serde_json::to_string(&timings).expect("timings")),
        ] {
            std::fs::write(folder.join(format!("{id}.{kind}.json")), body)
                .map_err(|e| e.to_string())?;
            std::fs::write(folder.join(format!("{id}.{kind}.meta.json")), &meta)
                .map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

// ---------------------------------------------------------------- report

#[derive(Debug, Serialize, PartialEq)]
pub struct Report {
    /// The few numbers the dashboard (#262) shows.
    pub headlines: Headlines,
    pub games: u64,
    pub installs: u64,
    /// Content version → games replayed on it.
    pub content_versions: BTreeMap<String, u64>,
    /// Reason → games that couldn't be used.
    pub dropped: BTreeMap<String, u64>,
    pub finished: u64,
    pub abandoned: u64,
    pub win_rate: f64,
    pub mean_turns: f64,
    pub median_turns: f64,
    /// Cause → share of finished games.
    pub endings: BTreeMap<String, f64>,
    pub elections_won: u64,
    pub elections_lost: u64,
    pub bots: Vec<BotLine>,
    pub dilemmas: Vec<DilemmaPicks>,
    pub seconds: Vec<Seconds>,
    /// Turn → abandoned games that stopped there.
    pub abandoned_at: BTreeMap<u32, u64>,
    /// Term → mean `lean` of the options players chose (-3 left .. +3 right).
    pub lean_by_term: BTreeMap<u32, f64>,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct Headlines {
    pub games: u64,
    pub installs: u64,
    pub player_win_rate: f64,
    pub greedy_win_rate: f64,
    pub random_win_rate: f64,
    /// The most common way players' games end.
    pub top_ending: String,
    /// Options flagged never or always picked.
    pub flagged_options: u64,
    pub abandoned: u64,
    pub dropped: u64,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct BotLine {
    pub policy: String,
    pub runs: u64,
    pub win_rate: f64,
    pub mean_turns: f64,
    pub endings: BTreeMap<String, f64>,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct DilemmaPicks {
    pub dilemma: String,
    pub decisions: u64,
    pub options: Vec<OptionPicks>,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct OptionPicks {
    pub label: String,
    pub picks: u64,
    pub share: f64,
    /// The greedy bot's share, when the option exists in today's content.
    pub greedy_share: Option<f64>,
    /// "never" or "always", when players and bots disagree.
    pub flag: Option<String>,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct Seconds {
    pub dilemma: String,
    pub decisions: u64,
    pub median: f64,
    pub p90: f64,
}

fn r3(x: f64) -> f64 {
    (x * 1000.0).round() / 1000.0
}

/// Nearest-rank percentile of sorted values.
fn percentile(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let rank = ((p * sorted.len() as f64).ceil() as usize).clamp(1, sorted.len());
    sorted[rank - 1]
}

pub(crate) struct GameFiles {
    install: String,
    replay: PathBuf,
    timing: Option<PathBuf>,
    pub(crate) game_version: String,
    /// The version that sent the timing file, if there is one.
    pub(crate) timing_version: Option<String>,
}

/// Every game in the folder, sorted, at most [`MAX_GAMES_PER_INSTALL`] each.
pub(crate) fn list_games(
    dir: &Path,
    dropped: &mut BTreeMap<String, u64>,
) -> Result<Vec<GameFiles>, String> {
    let mut installs: Vec<(String, PathBuf)> = std::fs::read_dir(dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .filter_map(|e| e.ok())
        .filter(|e| e.path().is_dir())
        .filter_map(|e| {
            let name = e.file_name().into_string().ok()?;
            is_uuid(&name).then(|| (name, e.path()))
        })
        .collect();
    installs.sort();
    let mut games = Vec::new();
    for (install, folder) in installs {
        let mut ids: Vec<String> = std::fs::read_dir(&folder)
            .map_err(|e| e.to_string())?
            .filter_map(|e| e.ok()?.file_name().into_string().ok())
            .filter_map(|n| n.strip_suffix(".replay.json").map(str::to_string))
            .filter(|id| is_uuid(id))
            .collect();
        ids.sort();
        if ids.len() > MAX_GAMES_PER_INSTALL {
            *dropped.entry("over_install_cap".into()).or_default() +=
                (ids.len() - MAX_GAMES_PER_INSTALL) as u64;
            ids.truncate(MAX_GAMES_PER_INSTALL);
        }
        for id in ids {
            let timing = folder.join(format!("{id}.timing.json"));
            let version = |kind: &str| {
                std::fs::read_to_string(folder.join(format!("{id}.{kind}.meta.json")))
                    .ok()
                    .and_then(|t| serde_json::from_str::<FileMeta>(&t).ok())
                    .map(|m| m.game_version)
            };
            let timing = timing.is_file().then_some(timing);
            games.push(GameFiles {
                install: install.clone(),
                replay: folder.join(format!("{id}.replay.json")),
                game_version: version("replay").unwrap_or_default(),
                timing_version: timing.as_ref().and_then(|_| version("timing")),
                timing,
            });
        }
    }
    Ok(games)
}

/// What a git command prints, or `None` if it fails.
pub(crate) fn git(args: &[&str]) -> Option<String> {
    let out = Command::new("git").args(args).output().ok()?;
    let text = String::from_utf8(out.stdout).ok()?;
    out.status.success().then_some(text)
}

/// The hash of the content folder at a git ref: equal hashes, equal content.
pub(crate) fn content_at_ref(git_ref: &str) -> Option<String> {
    let path = format!("{git_ref}:content");
    let hash = git(&["rev-parse", "--verify", "--end-of-options", &path])?;
    hash.lines().last().map(str::to_string)
}

/// Content from a git ref, extracted into a temporary folder. `None` if the
/// ref is unknown here or its content doesn't load with this build.
fn content_at(git_ref: &str) -> Option<Arc<Content>> {
    let top = git(&["rev-parse", "--show-toplevel"])?.trim().to_string();
    let temp =
        std::env::temp_dir().join(format!("polsim-content-{}-{git_ref}", std::process::id()));
    let _ = std::fs::remove_dir_all(&temp);
    std::fs::create_dir_all(&temp).ok()?;
    let archive = Command::new("git")
        .args([
            "-C",
            &top,
            "archive",
            "--format=tar",
            "--end-of-options",
            git_ref,
            "content",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let ok = Command::new("tar")
        .arg("-x")
        .arg("-C")
        .arg(&temp)
        .stdin(archive.stdout?)
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success());
    let content = if ok {
        Content::load_dir(temp.join("content")).ok().map(Arc::new)
    } else {
        None
    };
    let _ = std::fs::remove_dir_all(&temp);
    content
}

#[derive(Default)]
struct Tally {
    games: u64,
    installs: BTreeSet<String>,
    versions: BTreeMap<String, u64>,
    finished: u64,
    wins: u64,
    turns: Vec<f64>,
    endings: BTreeMap<String, u64>,
    elections_won: u64,
    elections_lost: u64,
    /// dilemma → option label → picks (labels in the order first seen).
    picks: BTreeMap<String, Vec<(String, u64)>>,
    seconds: BTreeMap<String, Vec<f64>>,
    abandoned_at: BTreeMap<u32, u64>,
    lean: BTreeMap<u32, (f64, u64)>,
}

/// One option taken in a replayed game.
#[derive(Debug, Clone)]
pub(crate) struct Pick {
    pub(crate) dilemma: String,
    pub(crate) label: String,
    pub(crate) lean: i32,
    pub(crate) term: u32,
}

/// What a replayed game tells us.
#[derive(Debug, Clone, Default)]
pub(crate) struct Played {
    pub(crate) install: String,
    pub(crate) picks: Vec<Pick>,
    /// How it ended (`Ending::cause`), or `None` if it was left unfinished.
    pub(crate) cause: Option<String>,
    /// Months from the first day in office to the last.
    pub(crate) months: u32,
    pub(crate) content_version: String,
    pub(crate) seconds: Vec<(String, f64)>,
    pub(crate) turn: u32,
    pub(crate) won: bool,
    pub(crate) elections_won: u64,
    pub(crate) elections_lost: u64,
}

/// Replay one game, or say why it can't be used.
pub(crate) fn replay_game(
    current: &Arc<Content>,
    cache: &mut BTreeMap<String, Option<Arc<Content>>>,
    files: &GameFiles,
) -> Result<Played, &'static str> {
    let text = std::fs::read_to_string(&files.replay).map_err(|_| "unreadable")?;
    let replay = Replay::from_json(&text).map_err(|_| "corrupt")?;
    let timings: Vec<f64> = files
        .timing
        .as_ref()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|t| serde_json::from_str::<Vec<f64>>(&t).ok())
        .filter(|t| t.iter().all(|s| (0.0..=900.0).contains(s)))
        .unwrap_or_default();

    let mut game = match replay.start(Arc::clone(current)) {
        Ok(g) => g,
        Err(ReplayError::ContentChanged { .. }) => {
            let mut found = None;
            for r in git_refs(&files.game_version) {
                let content = cache.entry(r.clone()).or_insert_with(|| content_at(&r));
                if let Some(c) = content
                    && let Ok(g) = replay.start(Arc::clone(c))
                {
                    found = Some(g);
                    break;
                }
            }
            found.ok_or("content_unavailable")?
        }
        Err(_) => return Err("corrupt"),
    };

    let mut picks: Vec<Pick> = Vec::new();
    let mut seconds: Vec<(String, f64)> = Vec::new();
    // Time spent before calling a cabinet vote belongs to the decision that
    // carries it out.
    let mut before_choice = 0.0;
    for (step, action) in replay.actions.iter().enumerate() {
        let term = game.term();
        if let Action::Choose {
            dilemma, option, ..
        } = action
            && let Some(d) = game.current_dilemma()
            && let Some(choice) = d.options.get(*option)
        {
            picks.push(Pick {
                dilemma: dilemma.clone(),
                label: choice.label.clone(),
                lean: choice.lean,
                term,
            });
        }
        if let Action::Choose { dilemma, .. } | Action::Defer { dilemma } = action
            && let Some(s) = timings.get(step)
            && *s > 0.0
        {
            seconds.push((dilemma.clone(), *s + std::mem::take(&mut before_choice)));
        }
        if let Action::Vote { .. } | Action::Write { .. } = action {
            before_choice += timings.get(step).copied().unwrap_or(0.0);
        }
        replay.apply(&mut game, step).map_err(|_| "diverged")?;
    }

    let elections = &game.state.elections;
    Ok(Played {
        install: files.install.clone(),
        picks,
        cause: game.state.ending.as_ref().map(|e| e.cause()),
        months: game.month(),
        content_version: game.content.version().to_string(),
        seconds,
        turn: game.state.turn,
        won: game.state.ending.as_ref().is_some_and(|e| e.is_win()),
        elections_won: elections.iter().filter(|e| e.won).count() as u64,
        elections_lost: elections.iter().filter(|e| !e.won).count() as u64,
    })
}

impl Tally {
    fn add(&mut self, game: Played) {
        self.games += 1;
        self.installs.insert(game.install);
        *self.versions.entry(game.content_version).or_default() += 1;
        for p in game.picks {
            let options = self.picks.entry(p.dilemma).or_default();
            match options.iter_mut().find(|(l, _)| *l == p.label) {
                Some((_, n)) => *n += 1,
                None => options.push((p.label, 1)),
            }
            let l = self.lean.entry(p.term).or_default();
            l.0 += p.lean as f64;
            l.1 += 1;
        }
        for (dilemma, s) in game.seconds {
            self.seconds.entry(dilemma).or_default().push(s);
        }
        self.elections_won += game.elections_won;
        self.elections_lost += game.elections_lost;
        match game.cause {
            Some(cause) => {
                self.finished += 1;
                self.wins += game.won as u64;
                self.turns.push(game.turn as f64);
                *self.endings.entry(cause).or_default() += 1;
            }
            None => *self.abandoned_at.entry(game.turn).or_default() += 1,
        }
    }
}

pub fn report(current: &Arc<Content>, dir: &Path, bot_runs: u64) -> Result<Report, String> {
    let mut dropped = BTreeMap::new();
    let games = list_games(dir, &mut dropped)?;
    let mut cache = BTreeMap::new();
    let mut t = Tally::default();
    for g in &games {
        match replay_game(current, &mut cache, g) {
            Ok(played) => t.add(played),
            Err(reason) => *dropped.entry(reason.to_string()).or_default() += 1,
        }
    }

    let share_map = |m: &BTreeMap<String, u64>, n: u64| -> BTreeMap<String, f64> {
        m.iter()
            .map(|(k, v)| (k.clone(), r3(*v as f64 / n.max(1) as f64)))
            .collect()
    };

    let mut bots = Vec::new();
    let mut greedy_picks: BTreeMap<String, Vec<(String, f64)>> = BTreeMap::new();
    for policy in [Policy::Greedy, Policy::Random] {
        let b = balance::run(Arc::clone(current), policy, bot_runs, 1);
        if policy == Policy::Greedy {
            for d in &current.dilemmas {
                if let Some(stats) = b.dilemmas.get(&d.id) {
                    greedy_picks.insert(
                        d.id.clone(),
                        d.options
                            .iter()
                            .zip(&stats.pick_share)
                            .map(|(o, s)| (o.label.clone(), *s))
                            .collect(),
                    );
                }
            }
        }
        bots.push(BotLine {
            policy: format!("{policy:?}").to_lowercase(),
            runs: b.runs,
            win_rate: r3(b.win_rate),
            mean_turns: r3(b.mean_turns),
            endings: share_map(&b.endings, b.runs),
        });
    }

    let mut dilemmas = Vec::new();
    for (id, options) in &t.picks {
        let decisions: u64 = options.iter().map(|(_, n)| n).sum();
        let bot = greedy_picks.get(id);
        // Options the bots know that players never picked count too.
        let mut all: Vec<(String, u64)> = options.clone();
        if let Some(b) = bot {
            for (label, _) in b {
                if !all.iter().any(|(l, _)| l == label) {
                    all.push((label.clone(), 0));
                }
            }
        }
        let options = all
            .into_iter()
            .map(|(label, picks)| {
                let share = picks as f64 / decisions.max(1) as f64;
                let greedy_share = bot
                    .and_then(|b| b.iter().find(|(l, _)| *l == label))
                    .map(|(_, s)| *s);
                let flag = match greedy_share {
                    Some(g) if decisions >= MIN_DECISIONS_TO_FLAG => {
                        if picks == 0 && g >= 0.1 {
                            Some("never".to_string())
                        } else if picks == decisions && g <= 0.9 {
                            Some("always".to_string())
                        } else {
                            None
                        }
                    }
                    _ => None,
                };
                OptionPicks {
                    label,
                    picks,
                    share: r3(share),
                    greedy_share: greedy_share.map(r3),
                    flag,
                }
            })
            .collect();
        dilemmas.push(DilemmaPicks {
            dilemma: id.clone(),
            decisions,
            options,
        });
    }

    let mut seconds: Vec<Seconds> = t
        .seconds
        .iter_mut()
        .map(|(id, v)| {
            v.sort_by(f64::total_cmp);
            Seconds {
                dilemma: id.clone(),
                decisions: v.len() as u64,
                median: r3(percentile(v, 0.5)),
                p90: r3(percentile(v, 0.9)),
            }
        })
        .collect();
    seconds.sort_by(|a, b| {
        b.median
            .total_cmp(&a.median)
            .then(a.dilemma.cmp(&b.dilemma))
    });

    t.turns.sort_by(f64::total_cmp);
    let bot_win = |p: &str| {
        bots.iter()
            .find(|b| b.policy == p)
            .map_or(0.0, |b| b.win_rate)
    };
    let headlines = Headlines {
        games: t.games,
        installs: t.installs.len() as u64,
        player_win_rate: r3(t.wins as f64 / t.finished.max(1) as f64),
        greedy_win_rate: bot_win("greedy"),
        random_win_rate: bot_win("random"),
        top_ending: t
            .endings
            .iter()
            .max_by(|a, b| a.1.cmp(b.1).then(b.0.cmp(a.0)))
            .map(|(k, _)| k.clone())
            .unwrap_or_default(),
        flagged_options: dilemmas
            .iter()
            .flat_map(|d| &d.options)
            .filter(|o| o.flag.is_some())
            .count() as u64,
        abandoned: t.abandoned_at.values().sum(),
        dropped: dropped.values().sum(),
    };
    Ok(Report {
        headlines,
        games: t.games,
        installs: t.installs.len() as u64,
        content_versions: t.versions,
        dropped,
        finished: t.finished,
        abandoned: t.abandoned_at.values().sum(),
        win_rate: r3(t.wins as f64 / t.finished.max(1) as f64),
        mean_turns: r3(t.turns.iter().sum::<f64>() / t.turns.len().max(1) as f64),
        median_turns: percentile(&t.turns, 0.5),
        endings: share_map(&t.endings, t.finished),
        elections_won: t.elections_won,
        elections_lost: t.elections_lost,
        bots,
        dilemmas,
        seconds,
        abandoned_at: t.abandoned_at,
        lean_by_term: t
            .lean
            .into_iter()
            .map(|(term, (sum, n))| (term, r3(sum / n.max(1) as f64)))
            .collect(),
    })
}

fn pct(x: f64) -> String {
    format!("{:.0}%", x * 100.0)
}

pub fn markdown(r: &Report) -> String {
    use std::fmt::Write;
    let mut s = String::new();
    let _ = writeln!(s, "# Telemetry report\n");
    let _ = writeln!(s, "## Coverage\n");
    let _ = writeln!(
        s,
        "{} games from {} installs ({} finished, {} abandoned).\n",
        r.games, r.installs, r.finished, r.abandoned
    );
    for (v, n) in &r.content_versions {
        let _ = writeln!(s, "- content `{v}`: {n} games");
    }
    if r.dropped.is_empty() {
        let _ = writeln!(s, "- dropped: none");
    } else {
        for (why, n) in &r.dropped {
            let _ = writeln!(s, "- dropped ({why}): {n}");
        }
    }

    let _ = writeln!(s, "\n## How games end\n");
    let _ = writeln!(
        s,
        "| | Players | {} |",
        r.bots
            .iter()
            .map(|b| format!("{} bot", b.policy))
            .collect::<Vec<_>>()
            .join(" | ")
    );
    let _ = writeln!(s, "|---|---|{}", "---|".repeat(r.bots.len()));
    let _ = writeln!(
        s,
        "| Win rate | {} | {} |",
        pct(r.win_rate),
        r.bots
            .iter()
            .map(|b| pct(b.win_rate))
            .collect::<Vec<_>>()
            .join(" | ")
    );
    let _ = writeln!(
        s,
        "| Mean turns | {:.1} | {} |",
        r.mean_turns,
        r.bots
            .iter()
            .map(|b| format!("{:.1}", b.mean_turns))
            .collect::<Vec<_>>()
            .join(" | ")
    );
    let causes: BTreeSet<&String> = r
        .endings
        .keys()
        .chain(r.bots.iter().flat_map(|b| b.endings.keys()))
        .collect();
    for c in causes {
        let get = |m: &BTreeMap<String, f64>| pct(m.get(c).copied().unwrap_or(0.0));
        let _ = writeln!(
            s,
            "| `{c}` | {} | {} |",
            get(&r.endings),
            r.bots
                .iter()
                .map(|b| get(&b.endings))
                .collect::<Vec<_>>()
                .join(" | ")
        );
    }
    let _ = writeln!(
        s,
        "\nMedian turn reached in finished games: {}. Elections: {} won, {} lost.",
        r.median_turns, r.elections_won, r.elections_lost
    );

    let _ = writeln!(s, "\n## Option pick rates\n");
    let _ = writeln!(
        s,
        "Flags: **never** means players never picked an option the greedy bot picks; **always** means players always picked one the bot doesn't (shown from {MIN_DECISIONS_TO_FLAG} decisions).\n"
    );
    let _ = writeln!(
        s,
        "| Dilemma | Option | Picks | Players | Greedy bot | Flag |"
    );
    let _ = writeln!(s, "|---|---|---|---|---|---|");
    for d in &r.dilemmas {
        for o in &d.options {
            let _ = writeln!(
                s,
                "| `{}` | {} | {}/{} | {} | {} | {} |",
                d.dilemma,
                o.label.replace('|', "/"),
                o.picks,
                d.decisions,
                pct(o.share),
                o.greedy_share.map(pct).unwrap_or_else(|| "–".into()),
                o.flag
                    .as_deref()
                    .map(|f| format!("**{f}**"))
                    .unwrap_or_default()
            );
        }
    }

    let _ = writeln!(s, "\n## Agonised over (seconds per decision)\n");
    let _ = writeln!(s, "| Dilemma | Decisions | Median | 90th pct |");
    let _ = writeln!(s, "|---|---|---|---|");
    for x in r.seconds.iter().take(20) {
        let _ = writeln!(
            s,
            "| `{}` | {} | {:.1} | {:.1} |",
            x.dilemma, x.decisions, x.median, x.p90
        );
    }

    let _ = writeln!(s, "\n## Abandonment\n");
    if r.abandoned_at.is_empty() {
        let _ = writeln!(s, "No abandoned games.");
    } else {
        let _ = writeln!(s, "| Stopped at turn | Games |");
        let _ = writeln!(s, "|---|---|");
        for (turn, n) in &r.abandoned_at {
            let _ = writeln!(s, "| {turn} | {n} |");
        }
    }

    let _ = writeln!(s, "\n## Lean drift\n");
    let _ = writeln!(
        s,
        "Mean lean of the options players chose (-3 left .. +3 right).\n"
    );
    let _ = writeln!(s, "| Term | Mean lean |");
    let _ = writeln!(s, "|---|---|");
    for (term, lean) in &r.lean_by_term {
        let _ = writeln!(s, "| {term} | {lean:+.2} |");
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dashboard_requests_are_signed_like_the_workers() {
        let text = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../telemetry/worker/test/vectors.json"
        ))
        .unwrap();
        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
        let cases = v["cases"].as_array().unwrap();
        assert!(!cases.is_empty());
        for c in cases {
            let s = |k: &str| c[k].as_str().unwrap();
            let ts: u64 = s("timestamp").parse().unwrap();
            assert_eq!(
                sign(s("key"), ts, s("method"), s("path"), s("body").as_bytes()),
                s("signature")
            );
        }
        assert_eq!(url_path("https://dash.example/v1/files"), "/v1/files");
        assert_eq!(
            url_path("https://dash.example/sub/v1/files"),
            "/sub/v1/files"
        );
    }

    #[test]
    fn uuids_and_days() {
        assert!(is_uuid("0b6e4f1c-6a8e-4c1e-9d43-5b2f3a1c7e90"));
        assert!(!is_uuid("0B6E4F1C-6A8E-4C1E-9D43-5B2F3A1C7E90"));
        assert!(!is_uuid("../../etc/passwd-aaaaaaaaaaaaaaaaaaaaaaa"));
        assert!(is_day("2026-12-08"));
        assert!(!is_day("2026-12-8"));
    }

    #[test]
    fn git_refs_only_take_tags_and_hashes() {
        assert_eq!(git_refs("v0.0.5 (26a8736)"), vec!["26a8736", "v0.0.5"]);
        assert_eq!(git_refs("v0.0.5"), vec!["v0.0.5"]);
        assert!(git_refs("--upload-pack=evil (zzz)").is_empty());
        assert!(git_refs("v1.2 (26a8736; rm -rf)").is_empty());
    }

    #[test]
    fn percentile_is_nearest_rank() {
        let v = [1.0, 2.0, 3.0, 4.0, 10.0];
        assert_eq!(percentile(&v, 0.5), 3.0);
        assert_eq!(percentile(&v, 0.9), 10.0);
        assert_eq!(percentile(&[], 0.5), 0.0);
    }
}
