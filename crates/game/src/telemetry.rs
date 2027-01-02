//! Opt-in telemetry (#254): the player's consent, a queue on disk and a
//! background sender. The design and the upload schema are in
//! `docs/TELEMETRY.md`; what players are told is `docs/PRIVACY.md`, built
//! into the game and shown from the consent card and Options → Privacy.
//!
//! - Nothing is queued or sent until the player has answered both consent
//!   questions, and only what they agreed to.
//! - Only release builds send: the endpoint and key come from
//!   `LEADER_TELEMETRY_URL` and `LEADER_TELEMETRY_KEY` at compile time.
//!   Without both, or in automated runs, telemetry is off entirely.
//! - The install secret and the key never go into the queue file, the
//!   "What's sent" view or logs. The secret is added to a batch only as it
//!   is sent.
//! - The sender is a thread fed through a channel: it never blocks a frame,
//!   and network problems only mean items wait in the queue for later.
//!
//! The sim is untouched: everything is read from `sim::Game` as it is.

use crate::lang;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The player-facing page, as built into this binary.
pub(crate) const PRIVACY_MD: &str = include_str!("../../../docs/PRIVACY.md");
/// The same page online, for the "Open online" button.
pub(crate) const PRIVACY_URL: &str =
    "https://github.com/Earlyflash/TheWeightOfOfficeGame/blob/main/docs/PRIVACY.md";

const SCHEMA_VERSION: u32 = 1;
const QUEUE_FILE: &str = "telemetry-queue.jsonl";
/// The game ID and decision timings of the game in the save slot, so a
/// continued game keeps its ID. It sits beside `autosave.json`.
const GAME_FILE: &str = "telemetry-game.json";

/// Each save slot's file; the first keeps the name from before the slots.
fn game_file(slot: usize) -> String {
    match slot {
        0 => GAME_FILE.into(),
        n => format!("telemetry-game-{}.json", n + 1),
    }
}
/// The queue's size limit; the oldest items go first.
const QUEUE_CAP: usize = 2 * 1024 * 1024;
const SEND_EVERY: Duration = Duration::from_secs(10 * 60);
const FIRST_RETRY: Duration = Duration::from_secs(30);
/// Seconds on one decision are capped here (the Worker's limit too).
const TIMING_CAP: f32 = 900.0;
/// Per batch, from the Worker's limits.
const BATCH_EVENTS: usize = 200;
const BATCH_FILES: usize = 10;

/// Every event type the client can send, with every `data` key it may
/// carry. `docs/PRIVACY.md` must name each one (a test checks), and
/// [`Telemetry::event`] refuses anything not listed here.
pub(crate) const EVENTS: &[(&str, &[&str])] = &[
    (
        "session_start",
        &[
            "os",
            "screen",
            "ui_scale",
            "palette",
            "reduced_motion",
            "dyslexic_font",
            "hidden_stats",
            "briefed",
            "timers",
            "gamepad",
        ],
    ),
    ("session_end", &["minutes", "decisions"]),
    ("game_start", &["scenario", "seed"]),
    ("election", &["turn", "result", "seats"]),
    ("game_over", &["cause", "turn", "elections_won"]),
    ("crash", &["turn", "panic"]),
];

/// Every kind of file the client can send. Also checked against the page.
pub(crate) const FILE_KINDS: &[&str] = &["replay", "timing", "crash_log"];

/// The players' two answers and the install's identity, as kept in
/// `settings.toml`. `None` means not answered yet.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Consent {
    pub share: Option<bool>,
    pub crashes: Option<bool>,
}

impl Consent {
    pub(crate) fn answered(&self) -> bool {
        self.share.is_some() && self.crashes.is_some()
    }
}

/// A random install ID and secret. Neither comes from the hardware.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Identity {
    pub id: String,
    pub secret: String,
}

impl Identity {
    pub(crate) fn fresh() -> Self {
        let mut bytes = [0u8; 32];
        if getrandom::fill(&mut bytes).is_err() {
            // No randomness: an all-zero secret would be guessable, so
            // derive one from a second UUID pair instead.
            let a = uuid::Uuid::new_v4();
            let b = uuid::Uuid::new_v4();
            bytes[..16].copy_from_slice(a.as_bytes());
            bytes[16..].copy_from_slice(b.as_bytes());
        }
        Identity {
            id: uuid::Uuid::new_v4().to_string(),
            secret: hex(&bytes),
        }
    }

    /// Usable as it stands (read back from a settings file).
    pub(crate) fn valid(&self) -> bool {
        uuid::Uuid::parse_str(&self.id).is_ok()
            && self.secret.len() == 64
            && self
                .secret
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    }
}

/// Where uploads go and the key they're signed with.
#[derive(Clone)]
pub(crate) struct Config {
    /// e.g. `https://telemetry.example.workers.dev`, without a trailing `/`.
    pub url: String,
    pub key_id: String,
    pub key: String,
}

impl std::fmt::Debug for Config {
    /// Never print the key.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Config") // lang-ok: a debug print
            .field("url", &self.url)
            .field("key_id", &self.key_id)
            .finish_non_exhaustive()
    }
}

// The build key, held as bytes mixed with a mask rather than as one plain
// string. That only keeps it out of `strings`; anyone determined can still
// recover it (docs/TELEMETRY.md, "Security model").
const RAW_KEY: &str = match option_env!("LEADER_TELEMETRY_KEY") {
    Some(k) => k,
    None => "",
};
const MASK: [u8; 8] = [0x5a, 0xc3, 0x17, 0x8e, 0x2b, 0xf0, 0x64, 0x99];
const HIDDEN_KEY: [u8; RAW_KEY.len()] = mix(RAW_KEY.as_bytes());

const fn mix<const N: usize>(b: &[u8]) -> [u8; N] {
    let mut out = [0u8; N];
    let mut i = 0;
    while i < N {
        out[i] = b[i] ^ MASK[i % 8] ^ (i as u8).wrapping_mul(31);
        i += 1;
    }
    out
}

fn unmix(b: &[u8]) -> Vec<u8> {
    b.iter()
        .enumerate()
        .map(|(i, x)| x ^ MASK[i % 8] ^ (i as u8).wrapping_mul(31))
        .collect()
}

impl Config {
    /// What this build was compiled with, or `None` (every build but a
    /// release tag's), in which case nothing is queued or sent.
    pub(crate) fn from_build() -> Option<Config> {
        let url = option_env!("LEADER_TELEMETRY_URL")?;
        let key = String::from_utf8(unmix(&HIDDEN_KEY)).ok()?;
        Config::new(url, &key)
    }

    /// `key` is `id:secret`. Only `https://` URLs, or plain `http://` to
    /// this machine for a local Worker (`npm run dev`) and tests.
    pub(crate) fn new(url: &str, key: &str) -> Option<Config> {
        let url = url.trim().trim_end_matches('/');
        let local = ["http://127.0.0.1:", "http://localhost:"]
            .iter()
            .any(|p| url.starts_with(p));
        if !(url.starts_with("https://") || local) {
            return None;
        }
        let (key_id, key) = key.split_once(':')?;
        if key_id.is_empty() || key.is_empty() {
            return None;
        }
        Some(Config {
            url: url.into(),
            key_id: key_id.into(),
            key: key.into(),
        })
    }

    /// The path part of `url` + `route`, as signed.
    fn path(&self, route: &str) -> String {
        let after = self.url.split_once("://").map(|(_, r)| r).unwrap_or("");
        let base = after.find('/').map(|i| &after[i..]).unwrap_or("");
        format!("{base}{route}")
    }
}

/// `hex(HMAC-SHA256(key, timestamp \n METHOD \n path \n hex(sha256(body))))`,
/// as `docs/TELEMETRY.md` ("Signing") and the Worker define it.
pub(crate) fn sign(key: &str, timestamp: u64, method: &str, path: &str, body: &[u8]) -> String {
    use hmac::{KeyInit, Mac};
    use sha2::{Digest, Sha256};
    let canonical = format!(
        "{timestamp}\n{method}\n{path}\n{}",
        hex(&Sha256::digest(body))
    );
    let mut mac =
        hmac::Hmac::<Sha256>::new_from_slice(key.as_bytes()).expect("HMAC takes any key length");
    mac.update(canonical.as_bytes());
    hex(&mac.finalize().into_bytes())
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// One queued event, as uploaded.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Event {
    pub seq: u64,
    #[serde(rename = "type")]
    pub kind: String,
    pub date: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub game_id: Option<String>,
    pub data: BTreeMap<String, Value>,
}

/// One queued file, as uploaded.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct File {
    pub kind: String,
    pub id: String,
    pub body: String,
}

/// A line of the queue file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Item {
    /// Local number, to take exactly the sent items off the queue.
    n: u64,
    /// The build that queued it; a batch holds one version.
    version: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    event: Option<Event>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    file: Option<File>,
    /// Part of a crash report, like the replay that goes with one.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    crash: bool,
}

impl Item {
    /// Crash reports (#255) answer to the second question; everything else
    /// to "Share how I play".
    fn is_crash(&self) -> bool {
        self.crash
            || self.event.as_ref().is_some_and(|e| e.kind == "crash")
            || self.file.as_ref().is_some_and(|f| f.kind == "crash_log")
    }
}

/// State shared with the sender thread.
struct Shared {
    items: Vec<Item>,
    next_n: u64,
    queue_path: Option<PathBuf>,
    identity: Identity,
    /// A line for Options → Privacy after "Delete my data".
    status: Option<String>,
}

impl Shared {
    fn persist(&self) {
        let Some(path) = &self.queue_path else {
            return;
        };
        let text: String = self
            .items
            .iter()
            .filter_map(|i| serde_json::to_string(i).ok())
            .map(|l| l + "\n")
            .collect();
        let tmp = path.with_extension("jsonl.tmp");
        let result = std::fs::write(&tmp, text).and_then(|()| std::fs::rename(&tmp, path));
        if let Err(e) = result {
            eprintln!("telemetry queue: {e}");
        }
    }

    /// Drop the oldest items until the queue fits its cap.
    fn cap(&mut self) {
        let mut size: usize = self
            .items
            .iter()
            .map(|i| serde_json::to_string(i).map(|s| s.len() + 1).unwrap_or(0))
            .sum();
        while size > QUEUE_CAP && !self.items.is_empty() {
            let gone = self.items.remove(0);
            size -= serde_json::to_string(&gone)
                .map(|s| s.len() + 1)
                .unwrap_or(0);
        }
    }

    /// The next batch: the oldest items of one version, within the limits.
    fn batch(&self) -> Vec<Item> {
        let Some(version) = self.items.first().map(|i| i.version.clone()) else {
            return Vec::new();
        };
        let (mut events, mut files) = (0, 0);
        let mut out = Vec::new();
        for i in self.items.iter().filter(|i| i.version == version) {
            if i.event.is_some() && events < BATCH_EVENTS {
                events += 1;
                out.push(i.clone());
            } else if i.file.is_some() && files < BATCH_FILES {
                files += 1;
                out.push(i.clone());
            }
        }
        out
    }
}

/// The upload body for `items`. The only place the install secret is
/// written.
fn upload_body(items: &[Item], identity: &Identity) -> String {
    let version = items.first().map(|i| i.version.as_str()).unwrap_or("");
    let events: Vec<&Event> = items.iter().filter_map(|i| i.event.as_ref()).collect();
    let files: Vec<&File> = items.iter().filter_map(|i| i.file.as_ref()).collect();
    json!({
        "schema_version": SCHEMA_VERSION,
        "install_id": identity.id,
        "install_secret": identity.secret,
        "game_version": version,
        "events": events,
        "files": files,
    })
    .to_string()
}

enum Msg {
    Send,
    Delete(Identity),
}

/// The game being tracked: its ID and the seconds spent on each action so
/// far, one per entry of the replay's actions.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct Track {
    game_id: String,
    /// The game's seed, to tell its file from another game's.
    #[serde(default)]
    seed: u64,
    timings: Vec<f32>,
    /// `game_over` has been queued for it.
    #[serde(default)]
    over: bool,
    /// Elections already reported.
    #[serde(default)]
    elections: usize,
}

/// The game's side of telemetry. With no folder or no config it is inert.
pub(crate) struct Telemetry {
    dir: Option<PathBuf>,
    config: Option<Config>,
    consent: Consent,
    shared: Arc<Mutex<Shared>>,
    tx: Option<mpsc::Sender<Msg>>,
    seq: u64,
    track: Option<Track>,
    /// The save slot the current game is in.
    slot: usize,
    /// Seconds on the current decision so far.
    clock: f32,
    session_started: bool,
    session_began: Instant,
    decisions: u32,
}

impl Default for Telemetry {
    fn default() -> Self {
        Telemetry::off()
    }
}

impl Telemetry {
    /// Telemetry that does nothing (automated runs, builds without a key).
    pub(crate) fn off() -> Self {
        Telemetry {
            dir: None,
            config: None,
            consent: Consent::default(),
            shared: Arc::new(Mutex::new(Shared {
                items: Vec::new(),
                next_n: 1,
                queue_path: None,
                identity: Identity {
                    id: String::new(),
                    secret: String::new(),
                },
                status: None,
            })),
            tx: None,
            seq: 0,
            track: None,
            slot: 0,
            clock: 0.0,
            session_started: false,
            session_began: Instant::now(),
            decisions: 0,
        }
    }

    /// Start telemetry with the queue in `dir`. `None` for either means it
    /// stays off. Starts the sender thread when there is a config.
    pub(crate) fn start(
        dir: Option<PathBuf>,
        config: Option<Config>,
        consent: Consent,
        identity: Identity,
    ) -> Self {
        let mut t = Telemetry::off();
        let (Some(dir), Some(config)) = (dir, config) else {
            return t;
        };
        let (items, seq) = read_queue(&dir.join(QUEUE_FILE));
        let next_n = items.iter().map(|i| i.n).max().unwrap_or(0) + 1;
        t.seq = seq;
        t.shared = Arc::new(Mutex::new(Shared {
            items,
            next_n,
            queue_path: Some(dir.join(QUEUE_FILE)),
            identity,
            status: None,
        }));
        let (tx, rx) = mpsc::channel();
        let shared = Arc::clone(&t.shared);
        let cfg = config.clone();
        let spawned = std::thread::Builder::new()
            .name("telemetry".into())
            .spawn(move || sender(rx, shared, cfg));
        if spawned.is_ok() {
            t.tx = Some(tx);
        }
        t.dir = Some(dir);
        t.config = Some(config);
        t.set_consent(consent);
        t
    }

    /// Queue a report of the last run's crash, if the player sends crash
    /// reports and none has gone for it: a `crash` event, the scrubbed log
    /// and the game's replay so far. Each crash is reported once.
    fn report_crash(&mut self) {
        if !(self.available() && self.consent.answered() && self.consent.crashes == Some(true)) {
            return;
        }
        let Some(dir) = self.dir.clone() else {
            return;
        };
        let Some(c) = crate::crash::unsent(&dir) else {
            return;
        };
        let game_id = c.facts.seed.map(|seed| {
            // The slot written last, if two careers share a seed.
            (0..crate::save::SLOTS)
                .map(|slot| dir.join(game_file(slot)))
                .filter_map(|p| {
                    let track: Track =
                        serde_json::from_str(&std::fs::read_to_string(&p).ok()?).ok()?;
                    let written = std::fs::metadata(&p).and_then(|m| m.modified()).ok();
                    (track.seed == seed).then_some((written, track))
                })
                .max_by_key(|(written, _)| *written)
                .map(|(_, t)| t)
                .map(|t| t.game_id)
                .unwrap_or_else(|| uuid::Uuid::new_v4().to_string())
        });
        self.seq += 1;
        let event = Event {
            seq: self.seq,
            kind: "crash".into(),
            date: today(),
            game_id: game_id.clone(),
            data: BTreeMap::from([
                ("turn".to_string(), json!(c.facts.turn)),
                ("panic".to_string(), json!(c.facts.panic)),
            ]),
        };
        self.push_item(Some(event), None, true);
        let log = File {
            kind: "crash_log".into(),
            id: uuid::Uuid::new_v4().to_string(),
            body: c.log,
        };
        self.push_item(None, Some(log), true);
        if let (Some(id), Some(replay)) = (game_id, c.facts.replay) {
            let replay = File {
                kind: "replay".into(),
                id,
                body: replay,
            };
            self.push_item(None, Some(replay), true);
        }
        crate::crash::mark_sent(&dir, &c.name);
        self.flush();
    }

    /// Telemetry can run at all in this build and run.
    pub(crate) fn available(&self) -> bool {
        self.dir.is_some() && self.config.is_some()
    }

    fn sharing(&self) -> bool {
        self.available() && self.consent.share == Some(true) && self.consent.answered()
    }

    /// New answers. Turning a kind off empties its part of the queue.
    pub(crate) fn set_consent(&mut self, consent: Consent) {
        self.consent = consent;
        let keep_play = self.consent.share == Some(true);
        let keep_crash = self.consent.crashes == Some(true);
        let mut s = self.shared.lock().expect("telemetry lock");
        let before = s.items.len();
        s.items
            .retain(|i| if i.is_crash() { keep_crash } else { keep_play });
        if s.items.len() != before {
            s.persist();
        }
        drop(s);
        self.report_crash();
    }

    /// The install ID in use.
    #[cfg(test)]
    pub(crate) fn install_id(&self) -> String {
        self.shared
            .lock()
            .expect("telemetry lock")
            .identity
            .id
            .clone()
    }

    /// A new install ID and secret. The queue (which was made under the old
    /// ID) is emptied.
    pub(crate) fn reset_identity(&mut self) -> Identity {
        let fresh = Identity::fresh();
        let mut s = self.shared.lock().expect("telemetry lock");
        s.identity = fresh.clone();
        s.items.clear();
        s.persist();
        fresh
    }

    /// Ask the server to delete everything of this install; the sender
    /// resets the identity once the server has confirmed. Returns false
    /// (nothing to delete) when this build never sends.
    pub(crate) fn delete_my_data(&mut self) -> bool {
        let Some(tx) = &self.tx else {
            return false;
        };
        let mut s = self.shared.lock().expect("telemetry lock");
        s.items.clear();
        s.persist();
        s.status = Some(lang::t("options.status.deleting").into());
        let _ = tx.send(Msg::Delete(s.identity.clone()));
        true
    }

    /// The identity the sender ended up with (it changes after a delete),
    /// and its last status line, for Options → Privacy.
    pub(crate) fn identity_and_status(&self) -> (Identity, Option<String>) {
        let s = self.shared.lock().expect("telemetry lock");
        (s.identity.clone(), s.status.clone())
    }

    /// The pending queue, pretty-printed, for "What's sent". Never holds the
    /// install secret or the key.
    pub(crate) fn pending(&self) -> String {
        let s = self.shared.lock().expect("telemetry lock");
        if s.items.is_empty() {
            return lang::t("privacy.nothing_waiting").into();
        }
        s.items
            .iter()
            .map(|i| {
                let v = match (&i.event, &i.file) {
                    (Some(e), _) => serde_json::to_value(e).unwrap_or_default(),
                    (_, Some(f)) => {
                        // Files are long: show their size and a start.
                        let start: String = f.body.chars().take(160).collect();
                        json!({
                            "file": f.kind,
                            "id": f.id,
                            "bytes": f.body.len(),
                            "starts": start,
                        })
                    }
                    _ => Value::Null,
                };
                serde_json::to_string_pretty(&v).unwrap_or_default()
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Queue an event, if the player shares how they play. Panics in debug
    /// builds on a type or key missing from [`EVENTS`].
    fn event(&mut self, kind: &str, game: bool, data: &[(&str, Value)]) {
        let allowed = EVENTS.iter().find(|(k, _)| *k == kind);
        debug_assert!(allowed.is_some(), "event {kind} isn't in EVENTS");
        let Some((_, keys)) = allowed else {
            return;
        };
        debug_assert!(
            data.iter().all(|(k, _)| keys.contains(k)),
            "{kind} has a key missing from EVENTS"
        );
        if !self.sharing() {
            return;
        }
        let game_id = if game {
            match &self.track {
                Some(t) => Some(t.game_id.clone()),
                None => return,
            }
        } else {
            None
        };
        self.seq += 1;
        let event = Event {
            seq: self.seq,
            kind: kind.into(),
            date: today(),
            game_id,
            data: data
                .iter()
                .filter(|(k, _)| keys.contains(k))
                .map(|(k, v)| (k.to_string(), v.clone()))
                .collect(),
        };
        self.push(Some(event), None);
    }

    /// Queue a file, replacing a queued one of the same kind and ID.
    fn file(&mut self, kind: &str, id: &str, body: String) {
        debug_assert!(FILE_KINDS.contains(&kind));
        if !self.sharing() {
            return;
        }
        {
            let mut s = self.shared.lock().expect("telemetry lock");
            s.items.retain(|i| {
                i.file
                    .as_ref()
                    .is_none_or(|f| !(f.kind == kind && f.id == id))
            });
        }
        let file = File {
            kind: kind.into(),
            id: id.into(),
            body,
        };
        self.push(None, Some(file));
    }

    fn push(&mut self, event: Option<Event>, file: Option<File>) {
        self.push_item(event, file, false);
    }

    fn push_item(&mut self, event: Option<Event>, file: Option<File>, crash: bool) {
        let mut s = self.shared.lock().expect("telemetry lock");
        let n = s.next_n;
        s.next_n += 1;
        s.items.push(Item {
            n,
            version: crate::crash::VERSION.into(),
            event,
            file,
            crash,
        });
        s.cap();
        s.persist();
    }

    /// Ask the sender to try now.
    pub(crate) fn flush(&self) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(Msg::Send);
        }
    }

    /// `session_start` hasn't been queued yet but would be now.
    pub(crate) fn session_due(&self) -> bool {
        !self.session_started && self.sharing()
    }

    /// Once per session, the first time sharing is on: the settings in use.
    pub(crate) fn session_start(&mut self, info: &[(&str, Value)]) {
        if self.session_started || !self.sharing() {
            return;
        }
        self.session_started = true;
        self.session_began = Instant::now();
        self.event("session_start", false, info);
        self.flush();
    }

    /// The next game started or resumed is in this save slot.
    pub(crate) fn use_slot(&mut self, slot: usize) {
        self.slot = slot;
    }

    /// A new game began. One with player packs (#628) isn't followed: with
    /// no track, nothing about it is queued.
    pub(crate) fn game_start(&mut self, game: &sim::Game) {
        if game.uses_packs() {
            self.track = None;
            return;
        }
        self.track = Some(Track {
            game_id: uuid::Uuid::new_v4().to_string(),
            seed: game.state.seed,
            timings: Vec::new(),
            over: false,
            elections: game.state.elections.len(),
        });
        self.clock = 0.0;
        let scenario = game.state.scenario.clone().unwrap_or_default();
        self.event(
            "game_start",
            true,
            &[
                ("scenario", json!(scenario)),
                ("seed", json!(game.state.seed.to_string())),
            ],
        );
        self.save_track();
    }

    /// The saved game was continued: pick its ID back up (or start a fresh
    /// one if the file is missing or belongs to another game).
    pub(crate) fn game_resumed(&mut self, game: &sim::Game) {
        if game.uses_packs() {
            self.track = None;
            return;
        }
        let saved = self
            .dir
            .as_ref()
            .and_then(|d| std::fs::read_to_string(d.join(game_file(self.slot))).ok())
            .and_then(|t| serde_json::from_str::<Track>(&t).ok())
            .filter(|t| t.seed == game.state.seed && t.timings.len() <= game.state.actions.len());
        let mut track = saved.unwrap_or_else(|| Track {
            game_id: uuid::Uuid::new_v4().to_string(),
            seed: game.state.seed,
            timings: Vec::new(),
            over: false,
            elections: game.state.elections.len(),
        });
        track.timings.resize(game.state.actions.len(), 0.0);
        self.track = Some(track);
        self.clock = 0.0;
    }

    /// Every frame while a game is on screen: `dt` seconds passed, and the
    /// clock runs only when `counting` (window focused, no pause menu).
    pub(crate) fn tick(&mut self, game: &sim::Game, dt: f32, counting: bool) {
        if !self.available() {
            return;
        }
        let Some(track) = self.track.as_mut() else {
            return;
        };
        if counting {
            self.clock = (self.clock + dt).min(TIMING_CAP);
        }
        let actions = game.state.actions.len();
        let mut changed = false;
        while track.timings.len() < actions {
            track.timings.push((self.clock * 10.0).round() / 10.0);
            self.clock = 0.0;
            self.decisions += 1;
            changed = true;
        }
        let new_elections: Vec<_> = game
            .state
            .elections
            .iter()
            .skip(track.elections)
            .cloned()
            .collect();
        track.elections = game.state.elections.len();
        for e in new_elections {
            let result = if e.hung {
                "hung"
            } else if e.won {
                "won"
            } else {
                "lost"
            };
            let seats = e.count.as_ref().map(|c| c.yours().seats);
            self.event(
                "election",
                true,
                &[
                    ("turn", json!(game.state.turn)),
                    ("result", json!(result)),
                    ("seats", json!(seats)),
                ],
            );
        }
        let over_now = game.is_over() && !self.track.as_ref().is_some_and(|t| t.over);
        if over_now {
            if let Some(t) = self.track.as_mut() {
                t.over = true;
            }
            let cause = game.state.ending.as_ref().map(|e| e.cause());
            let won = game.state.elections.iter().filter(|e| e.won).count();
            self.event(
                "game_over",
                true,
                &[
                    ("cause", json!(cause)),
                    ("turn", json!(game.state.turn)),
                    ("elections_won", json!(won)),
                ],
            );
            self.files(game);
            self.flush();
        }
        if changed || over_now {
            self.save_track();
        }
    }

    /// Queue the game's replay and timings (a snapshot if it isn't over).
    /// Not for a game that leaves subjects out (#625): the replay would say
    /// which, and without them it wouldn't replay.
    fn files(&mut self, game: &sim::Game) {
        let Some(track) = self.track.clone() else {
            return;
        };
        if game.skips_subjects() {
            return;
        }
        let Some(replay) = game.to_replay() else {
            return;
        };
        let mut timings = track.timings.clone();
        timings.resize(replay.actions.len(), 0.0);
        self.file("replay", &track.game_id, replay.to_json());
        self.file(
            "timing",
            &track.game_id,
            serde_json::to_string(&timings).unwrap_or_default(),
        );
    }

    /// The window is closing: a snapshot of an unfinished game, then
    /// `session_end`. Items wait in the queue for the next session.
    pub(crate) fn session_end(&mut self, game: Option<&sim::Game>) {
        if let Some(g) = game.filter(|g| !g.is_over() && !g.state.actions.is_empty()) {
            self.files(g);
        }
        if self.session_started {
            let minutes = (self.session_began.elapsed().as_secs_f32() / 60.0).round();
            self.event(
                "session_end",
                false,
                &[
                    ("minutes", json!(minutes as u32)),
                    ("decisions", json!(self.decisions)),
                ],
            );
        }
        self.save_track();
    }

    fn save_track(&self) {
        let (Some(dir), Some(track)) = (&self.dir, &self.track) else {
            return;
        };
        let _ = std::fs::create_dir_all(dir);
        if let Ok(text) = serde_json::to_string(track) {
            let _ = std::fs::write(dir.join(game_file(self.slot)), text);
        }
    }
}

/// The queue file's items and the highest `seq` in it.
fn read_queue(path: &Path) -> (Vec<Item>, u64) {
    let items: Vec<Item> = std::fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect();
    let seq = items
        .iter()
        .filter_map(|i| i.event.as_ref().map(|e| e.seq))
        .max()
        .unwrap_or(0);
    // A fresh session after the last one sent everything still needs seqs
    // the Worker hasn't seen: start from the clock's seconds, which only
    // grow, when the queue is empty.
    (items, seq.max(unix_secs() * 1000))
}

fn unix_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Today's UTC date, `YYYY-MM-DD`: the day only, never the time.
pub(crate) fn today() -> String {
    date_of(unix_secs())
}

fn date_of(secs: u64) -> String {
    // Days since 1970-01-01 to a civil date (Howard Hinnant's algorithm).
    let z = (secs / 86_400) as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

/// The sender thread: sends on request and every ten minutes, retrying with
/// backoff after a failure. It never panics the game: every error just
/// leaves the items queued.
fn sender(rx: mpsc::Receiver<Msg>, shared: Arc<Mutex<Shared>>, cfg: Config) {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .max_redirects(0)
        .http_status_as_error(false)
        .https_only(!cfg.url.starts_with("http://"))
        .timeout_global(Some(Duration::from_secs(30)))
        .build()
        .into();
    let mut wait = SEND_EVERY;
    loop {
        match rx.recv_timeout(wait) {
            Ok(Msg::Delete(identity)) => {
                let ok = delete(&agent, &cfg, &identity);
                let mut s = shared.lock().expect("telemetry lock");
                if ok {
                    s.identity = Identity::fresh();
                    s.status = Some(lang::t("options.status.deleted").into());
                } else {
                    s.status = Some(lang::t("options.status.unreachable").into());
                }
                continue;
            }
            Ok(Msg::Send) | Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        wait = match send_all(&agent, &cfg, &shared) {
            true => SEND_EVERY,
            false if wait >= SEND_EVERY => FIRST_RETRY,
            false => (wait * 2).min(SEND_EVERY),
        };
    }
}

/// Send batches until the queue is empty. False after a failure.
fn send_all(agent: &ureq::Agent, cfg: &Config, shared: &Arc<Mutex<Shared>>) -> bool {
    loop {
        let (batch, identity) = {
            let s = shared.lock().expect("telemetry lock");
            (s.batch(), s.identity.clone())
        };
        if batch.is_empty() {
            return true;
        }
        let body = upload_body(&batch, &identity);
        let status = post(agent, cfg, "/v1/upload", body.as_bytes());
        // 202: stored. 400: the Worker refused this batch for good (a bug
        // here), so drop it rather than retry it forever.
        let done = matches!(status, Some(202 | 400));
        if !done {
            return false;
        }
        let sent: Vec<u64> = batch.iter().map(|i| i.n).collect();
        let mut s = shared.lock().expect("telemetry lock");
        s.items.retain(|i| !sent.contains(&i.n));
        s.persist();
    }
}

// lang-ok: names in a request
fn signed<B>(
    req: ureq::RequestBuilder<B>,
    cfg: &Config,
    method: &str,
    route: &str,
    body: &[u8],
) -> ureq::RequestBuilder<B> {
    let ts = unix_secs();
    let sig = sign(&cfg.key, ts, method, &cfg.path(route), body);
    req.header("X-Key-Id", &cfg.key_id)
        .header("X-Timestamp", ts.to_string())
        .header("X-Signature", sig)
}

/// POST `body` and return the status, or `None` if the request failed.
// lang-ok: names in a request
fn post(agent: &ureq::Agent, cfg: &Config, route: &str, body: &[u8]) -> Option<u16> {
    let req = agent
        .post(format!("{}{route}", cfg.url))
        .header("Content-Type", "application/json");
    signed(req, cfg, "POST", route, body)
        .send(body)
        .ok()
        .map(|r| r.status().as_u16())
}

/// `DELETE /v1/install/{id}`: true once the server answered 204.
// lang-ok: names in a request
fn delete(agent: &ureq::Agent, cfg: &Config, identity: &Identity) -> bool {
    let route = format!("/v1/install/{}", identity.id);
    let req = agent
        .delete(format!("{}{route}", cfg.url))
        .header("X-Install-Secret", &identity.secret);
    signed(req, cfg, "DELETE", &route, b"")
        .call()
        .ok()
        .is_some_and(|r| r.status().as_u16() == 204)
}

#[cfg(test)]
mod tests;
