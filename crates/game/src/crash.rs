//! The build's version and the crash log (#64).
//!
//! A panic hook writes `crash-<UTC time>.log` to the settings folder with the
//! panic message, where it happened, a backtrace, the version and the seed
//! and turn of the game being played. It also leaves a marker, so the next
//! launch can offer to open the folder (see the title screen).
//!
//! Beside the log goes `crash-<UTC time>.json`: the turn, the panic's first
//! line and the game's replay so far. With "Send crash reports" on, the next
//! launch sends a scrubbed copy of the log and that replay (#255, see
//! `telemetry.rs` and `docs/PRIVACY.md`), once.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};

/// The version shown on the title screen and in crash logs, e.g.
/// `v0.0.3 (1a2b3c4)`.
pub(crate) const VERSION: &str = concat!(
    "v",
    env!("CARGO_PKG_VERSION"),
    " (",
    env!("LEADER_GIT_HASH"),
    ")"
);

/// Names the newest unread crash log, inside the settings folder.
const MARKER: &str = "last-crash.txt";
/// Names the last crash log a crash report was queued for.
const SENT: &str = "crash-sent.txt";
/// A sent crash log is cut to this many bytes (the Worker takes 128 KB).
const LOG_CAP: usize = 120 * 1024;
/// The panic's first line is cut to this many characters.
const PANIC_CAP: usize = 200;

static PLAYING: AtomicBool = AtomicBool::new(false);
/// The game in play has player packs in it.
static PACKS: AtomicBool = AtomicBool::new(false);
static SEED: AtomicU64 = AtomicU64::new(0);
static TURN: AtomicU32 = AtomicU32::new(0);
/// The game in play's replay so far, refreshed after each decision, and the
/// seed and action count it was made at.
static REPLAY: Mutex<Option<(u64, usize, String)>> = Mutex::new(None);

/// Remember the game in play, for the crash log. Called every frame.
pub(crate) fn note_game(game: Option<&sim::Game>) {
    PLAYING.store(game.is_some(), Ordering::Relaxed);
    let packs = game.is_some_and(sim::Game::uses_packs);
    PACKS.store(packs, Ordering::Relaxed);
    if let Some(g) = game {
        SEED.store(g.state.seed, Ordering::Relaxed);
        TURN.store(g.state.turn, Ordering::Relaxed);
        let key = (g.state.seed, g.state.actions.len());
        if let Ok(mut r) = REPLAY.try_lock() {
            let stale = r.as_ref().is_none_or(|(s, n, _)| (*s, *n) != key);
            // It goes with a crash report, and which subjects a player skips
            // never does (#625), nor anything of a game with packs (#628).
            if g.skips_subjects() || packs {
                *r = None;
            } else if stale {
                *r = g.to_replay().map(|rp| (key.0, key.1, rp.to_json()));
            }
        }
    }
}

/// What the panic hook knew about the game, saved beside the log.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct Facts {
    /// The game's seed and turn, if one was in play.
    #[serde(default)]
    pub seed: Option<u64>,
    #[serde(default)]
    pub turn: Option<u32>,
    /// The panic message's first line, unscrubbed.
    #[serde(default)]
    pub panic: String,
    /// The game's replay so far, as JSON.
    #[serde(default)]
    pub replay: Option<String>,
    /// It had player packs in it, so no report of it is ever sent.
    #[serde(default)]
    pub packs: bool,
}

/// The replay kept for the crash log, if it is of the game on `seed`.
pub(crate) fn noted_replay(seed: u64) -> Option<String> {
    let r = REPLAY.try_lock().ok()?;
    r.as_ref()
        .filter(|(s, _, _)| *s == seed)
        .map(|(_, _, j)| j.clone())
}

/// Install the panic hook. Without a folder (automated runs) panics behave
/// as before.
pub(crate) fn install(dir: Option<PathBuf>) {
    let Some(dir) = dir else {
        return;
    };
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let message = info
            .payload()
            .downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| info.payload().downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "(no message)".into()); // lang-ok: the crash log
        let location = info.location().map(|l| l.to_string());
        let backtrace = std::backtrace::Backtrace::force_capture().to_string();
        let game = PLAYING
            .load(Ordering::Relaxed)
            .then(|| (SEED.load(Ordering::Relaxed), TURN.load(Ordering::Relaxed)));
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let text = report(&message, location.as_deref(), &backtrace, game, secs);
        let replay = game.and_then(|(seed, _)| noted_replay(seed));
        let facts = Facts {
            seed: game.map(|g| g.0),
            turn: game.map(|g| g.1),
            panic: message.lines().next().unwrap_or("").to_string(),
            replay,
            packs: PACKS.load(Ordering::Relaxed),
        };
        match write(&dir, secs, &text, &facts) {
            Ok(path) => eprintln!("crash log written to {}", path.display()),
            Err(e) => eprintln!("could not write a crash log: {e}"),
        }
        default(info);
    }));
}

/// The crash log's text.
// lang-ok: the crash log
fn report(
    message: &str,
    location: Option<&str>,
    backtrace: &str,
    game: Option<(u64, u32)>,
    secs: u64,
) -> String {
    let game = match game {
        Some((seed, turn)) => format!("seed {seed}, turn {turn}"),
        None => "no game in progress".into(),
    };
    format!(
        "The Weight of Office {VERSION} crashed.\n\
         Time: {} UTC\n\
         Platform: {} {}\n\
         Game: {game}\n\
         Panic: {message}\n\
         At: {}\n\
         \n\
         Backtrace:\n{backtrace}\n",
        stamp(secs, true),
        std::env::consts::OS,
        std::env::consts::ARCH,
        location.unwrap_or("unknown"),
    )
}

/// Write the log, its facts and the marker that points at it.
fn write(dir: &Path, secs: u64, text: &str, facts: &Facts) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    let name = format!("crash-{}.log", stamp(secs, false));
    let path = dir.join(&name);
    std::fs::write(&path, text)?;
    if let Ok(json) = serde_json::to_string(facts) {
        std::fs::write(path.with_extension("json"), json)?;
    }
    std::fs::write(dir.join(MARKER), &name)?;
    Ok(path)
}

/// A crash the player hasn't been sent a report for yet, ready to send.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Unsent {
    /// The log's file name, to mark it sent.
    pub name: String,
    /// The scrubbed log.
    pub log: String,
    pub facts: Facts,
}

/// The last run's crash, if no report has been queued for it yet. Its log
/// is scrubbed already; [`Facts::panic`] is scrubbed and cut too. A crash
/// in a game with player packs (#628) is never reported: the log stays here.
pub(crate) fn unsent(dir: &Path) -> Option<Unsent> {
    let path = pending(dir)?;
    let name = path.file_name()?.to_string_lossy().into_owned();
    if std::fs::read_to_string(dir.join(SENT)).is_ok_and(|s| s.trim() == name) {
        return None;
    }
    let text = std::fs::read_to_string(&path).ok()?;
    let mut facts: Facts = std::fs::read_to_string(path.with_extension("json"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    if facts.packs {
        return None;
    }
    let (home, user) = whoami();
    facts.panic = scrub(&facts.panic, home.as_deref(), user.as_deref())
        .chars()
        .take(PANIC_CAP)
        .collect();
    Some(Unsent {
        name,
        log: sendable(&text, home.as_deref(), user.as_deref()),
        facts,
    })
}

/// Remember that a report for this log was queued, so it goes once.
pub(crate) fn mark_sent(dir: &Path, name: &str) {
    let _ = std::fs::write(dir.join(SENT), name);
}

/// A report for this log has been queued (for the title screen's note).
pub(crate) fn was_sent(log: &Path) -> bool {
    let (Some(dir), Some(name)) = (log.parent(), log.file_name()) else {
        return false;
    };
    std::fs::read_to_string(dir.join(SENT)).is_ok_and(|s| s.trim() == name.to_string_lossy())
}

/// This machine's home folder and user name, to scrub from crash logs.
fn whoami() -> (Option<String>, Option<String>) {
    let var = |k: &str| std::env::var(k).ok().filter(|v| !v.trim().is_empty());
    (
        var("HOME").or_else(|| var("USERPROFILE")),
        var("USER").or_else(|| var("USERNAME")),
    )
}

/// The log as sent: without its time of day, scrubbed and cut to size.
// lang-ok: the crash log
fn sendable(text: &str, home: Option<&str>, user: Option<&str>) -> String {
    let kept: String = text
        .lines()
        .filter(|l| !l.starts_with("Time: "))
        .map(|l| format!("{l}\n"))
        .collect();
    let mut out = scrub(&kept, home, user);
    if out.len() > LOG_CAP {
        let mut end = LOG_CAP;
        while !out.is_char_boundary(end) {
            end -= 1;
        }
        out.truncate(end);
        out.push_str("\n(cut)\n");
    }
    out
}

/// Replace home folders and the user name in paths with `~`: this
/// machine's `home` and `user`, and any `/home/<name>`, `/Users/<name>` or
/// `C:\Users\<name>` wherever they appear.
pub(crate) fn scrub(text: &str, home: Option<&str>, user: Option<&str>) -> String {
    let mut out = text.to_string();
    if let Some(h) = home
        .map(|h| h.trim_end_matches(['/', '\\']))
        .filter(|h| h.len() > 1)
    {
        out = out.replace(h, "~");
    }
    out = scrub_homes(&out);
    if let Some(u) = user.filter(|u| u.chars().count() >= 3) {
        out = replace_word(&out, u, "~");
    }
    out
}

/// `/home/<name>`, `/Users/<name>` and `X:\Users\<name>` (either slash,
/// any case) become `~`.
fn scrub_homes(text: &str) -> String {
    // lang-ok: parts of a path
    const PREFIXES: [&str; 4] = ["/home/", "/users/", ":\\users\\", ":/users/"];
    let lower = text.to_ascii_lowercase();
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < text.len() {
        let hit = PREFIXES.iter().find(|p| lower[i..].starts_with(*p));
        let Some(p) = hit else {
            let ch = text[i..].chars().next().unwrap_or(' ');
            out.push(ch);
            i += ch.len_utf8();
            continue;
        };
        let mut end = i + p.len();
        while end < text.len()
            && !matches!(
                bytes[end],
                b'/' | b'\\' | b' ' | b'"' | b'\'' | b'\n' | b':' | b')'
            )
        {
            end += 1;
        }
        if end == i + p.len() {
            out.push_str(&text[i..end]);
        } else {
            if p.starts_with(':') {
                // Drop the drive letter already copied.
                out.pop();
            }
            out.push('~');
        }
        i = end;
    }
    out
}

/// Replace `word` where it isn't part of a longer name.
fn replace_word(text: &str, word: &str, with: &str) -> String {
    let named = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(word) {
        let before = rest[..at].chars().next_back().or(out.chars().next_back());
        let after = rest[at + word.len()..].chars().next();
        out.push_str(&rest[..at]);
        if named(before) || named(after) {
            out.push_str(word);
        } else {
            out.push_str(with);
        }
        rest = &rest[at + word.len()..];
    }
    out.push_str(rest);
    out
}

/// The crash log left by the last run, if the player hasn't seen it yet.
pub(crate) fn pending(dir: &Path) -> Option<PathBuf> {
    let name = std::fs::read_to_string(dir.join(MARKER)).ok()?;
    let name = name.trim();
    // Only a plain file name in this folder, whatever the marker says.
    if name.is_empty() || name.contains(['/', '\\']) {
        return None;
    }
    let path = dir.join(name);
    path.is_file().then_some(path)
}

/// Forget the pending crash log (the log itself stays).
pub(crate) fn dismiss(dir: &Path) {
    let _ = std::fs::remove_file(dir.join(MARKER));
}

/// Open a folder in the system's file manager.
pub(crate) fn open_folder(dir: &Path) {
    let program = if cfg!(windows) {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    if let Err(e) = std::process::Command::new(program).arg(dir).spawn() {
        eprintln!("could not open {}: {e}", dir.display());
    }
}

/// Seconds since 1970 as a UTC time: `2026-12-06 03:08:00` for the log,
/// or `20261206-030800` for a file name.
fn stamp(secs: u64, readable: bool) -> String {
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let (h, m, s) = (rem / 3600, rem % 3600 / 60, rem % 60);
    // Civil date from days since the epoch (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let mo = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(mo <= 2);
    if readable {
        format!("{y:04}-{mo:02}-{d:02} {h:02}:{m:02}:{s:02}")
    } else {
        format!("{y:04}{mo:02}{d:02}-{h:02}{m:02}{s:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stamps_are_utc_dates() {
        assert_eq!(stamp(0, true), "1970-01-01 00:00:00");
        assert_eq!(stamp(951_782_400, false), "20000229-000000");
        assert_eq!(stamp(1_796_526_480, true), "2026-12-06 03:08:00");
    }

    #[test]
    fn the_log_says_what_build_and_game_crashed() {
        let text = report("boom", Some("src/main.rs:1:1"), "frames", Some((7, 12)), 0);
        assert!(text.contains(VERSION));
        assert!(text.contains("seed 7, turn 12"));
        assert!(text.contains("Panic: boom"));
        assert!(text.contains("At: src/main.rs:1:1"));
        assert!(text.contains("frames"));
        assert!(report("x", None, "", None, 0).contains("no game in progress"));
    }

    #[test]
    fn a_crash_is_offered_once_until_dismissed() {
        let dir = std::env::temp_dir().join(format!("leader-crash-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(pending(&dir), None);
        let path = write(&dir, 0, "log", &Facts::default()).unwrap();
        assert_eq!(path.file_name().unwrap(), "crash-19700101-000000.log");
        assert_eq!(pending(&dir), Some(path.clone()));
        dismiss(&dir);
        assert_eq!(pending(&dir), None);
        assert!(path.is_file(), "the log itself stays");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn scrubbed_logs_name_no_home_or_user() {
        let log = "Panic: can't open /home/alice/.config/leader/x\n\
                   at C:\\Users\\Alice\\AppData\\Roaming\\leader\n\
                   at c:/users/alice/src/main.rs:3\n\
                   at /Users/alice/Library\n\
                   at /srv/alice/build (alice) aliceson\n";
        let out = scrub(log, Some("/home/alice"), Some("alice"));
        assert!(!out.to_lowercase().contains("alice\\"), "{out}");
        assert!(!out.contains("/alice"), "{out}");
        assert!(!out.contains("(alice)"), "{out}");
        assert!(out.contains("~/.config/leader/x"), "{out}");
        assert!(out.contains("~\\AppData"), "{out}");
        assert!(out.contains("~/src/main.rs:3"), "{out}");
        assert!(out.contains("~/Library"), "{out}");
        assert!(out.contains("aliceson"), "longer names stay: {out}");
        // Without knowing the user, the usual home folders still go.
        let out = scrub(log, None, None);
        assert!(
            out.contains("~/.config") && out.contains("~\\AppData"),
            "{out}"
        );
    }

    #[test]
    fn a_sent_log_has_no_time_of_day_and_fits() {
        let text = report("boom", None, &"x".repeat(LOG_CAP * 2), Some((1, 2)), 0);
        let out = sendable(&text, None, None);
        assert!(!out.contains("Time:"));
        assert!(out.contains("Panic: boom"));
        assert!(out.len() <= LOG_CAP + 16);
    }

    #[test]
    fn an_unsent_crash_goes_once() {
        let dir = std::env::temp_dir().join(format!("leader-unsent-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let facts = Facts {
            seed: Some(7),
            turn: Some(3),
            panic: "boom".into(),
            replay: None,
            packs: false,
        };
        let path = write(&dir, 0, "log", &facts).unwrap();
        let u = unsent(&dir).unwrap();
        assert_eq!(u.facts, facts);
        // Not one from a game with player packs in it (#628).
        let packs = Facts {
            packs: true,
            ..facts.clone()
        };
        write(&dir, 0, "log", &packs).unwrap();
        assert_eq!(unsent(&dir), None);
        write(&dir, 0, "log", &facts).unwrap();
        assert!(!was_sent(&path));
        mark_sent(&dir, &u.name);
        assert!(was_sent(&path));
        assert_eq!(unsent(&dir), None);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
