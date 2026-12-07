//! The build's version and the crash log (#64).
//!
//! A panic hook writes `crash-<UTC time>.log` to the settings folder with the
//! panic message, where it happened, a backtrace, the version and the seed
//! and turn of the game being played. It also leaves a marker, so the next
//! launch can offer to open the folder (see the title screen).

use std::path::{Path, PathBuf};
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

static PLAYING: AtomicBool = AtomicBool::new(false);
static SEED: AtomicU64 = AtomicU64::new(0);
static TURN: AtomicU32 = AtomicU32::new(0);

/// Remember the game in play, for the crash log. Called every frame.
pub(crate) fn note_game(game: Option<&sim::Game>) {
    PLAYING.store(game.is_some(), Ordering::Relaxed);
    if let Some(g) = game {
        SEED.store(g.state.seed, Ordering::Relaxed);
        TURN.store(g.state.turn, Ordering::Relaxed);
    }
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
            .unwrap_or_else(|| "(no message)".into());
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
        match write(&dir, secs, &text) {
            Ok(path) => eprintln!("crash log written to {}", path.display()),
            Err(e) => eprintln!("could not write a crash log: {e}"),
        }
        default(info);
    }));
}

/// The crash log's text.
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

/// Write the log and the marker that points at it.
fn write(dir: &Path, secs: u64, text: &str) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    let name = format!("crash-{}.log", stamp(secs, false));
    let path = dir.join(&name);
    std::fs::write(&path, text)?;
    std::fs::write(dir.join(MARKER), &name)?;
    Ok(path)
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
        let path = write(&dir, 0, "log").unwrap();
        assert_eq!(path.file_name().unwrap(), "crash-19700101-000000.log");
        assert_eq!(pending(&dir), Some(path.clone()));
        dismiss(&dir);
        assert_eq!(pending(&dir), None);
        assert!(path.is_file(), "the log itself stays");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
