//! `polsim telemetry public`: the totals shown on the game's website
//! (#290), written to `site/data/play-stats.json`.
//!
//! What players are promised is `docs/PRIVACY.md`, "On the game's website";
//! the rules here keep it:
//!
//! - **Whose games:** only games started on a release whose `PRIVACY.md` has
//!   that section, and shared by a player who said yes to it. That release
//!   asks everyone again, so a shared game from it is a yes. A replay sent
//!   only with a crash report has no timing file, so it never counts.
//! - **Small groups hidden:** a figure needs [`MIN_GAMES`] games from
//!   [`MIN_PLAYERS`] players. Whatever is left out of a breakdown is lumped
//!   together, and the lump must be that big too, or it takes in the next
//!   smallest group until it is. Nothing hidden can be worked out by
//!   subtraction.
//! - **Small changes hidden:** the file is rewritten only when the number of
//!   games has moved by [`MIN_GAMES`], so comparing two versions of it never
//!   shows what one game added.
//!
//! The output has no dates, versions, IDs or raw counts of a group left out.

use crate::telemetry::{Played, content_at_ref, git, git_refs, list_games, replay_game};
use serde::{Deserialize, Serialize};
use sim::Content;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Arc;

pub const MIN_GAMES: usize = 10;
pub const MIN_PLAYERS: usize = 3;
const MAX_DILEMMAS: usize = 10;
/// The section of `docs/PRIVACY.md` that players must have been shown.
const NOTICE: &str = "## On the game's website";

/// `site/data/play-stats.json`. Everything missing is "not enough games yet".
#[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PublicStats {
    pub games: Option<usize>,
    /// How games end, most common first; "Other" last.
    pub endings: Vec<Share>,
    pub average_months: Option<u32>,
    pub dilemmas: Vec<PublicDilemma>,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub struct Share {
    pub label: String,
    pub percent: u32,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub struct PublicDilemma {
    pub title: String,
    pub most: Share,
    /// Missing when the least popular option was picked too rarely to show.
    pub least: Option<Share>,
}

/// The games behind one figure, as (player, game) pairs.
type Group = BTreeSet<(usize, usize)>;

fn big_enough(g: &Group) -> bool {
    let players: BTreeSet<usize> = g.iter().map(|(p, _)| *p).collect();
    g.len() >= MIN_GAMES && players.len() >= MIN_PLAYERS
}

/// The groups that can be shown, largest first, and everything else lumped
/// together. The lump is empty or itself big enough. `None` if nothing can
/// be shown.
fn hide_small(groups: BTreeMap<String, Group>) -> Option<(Vec<(String, Group)>, Group)> {
    let (mut shown, small): (Vec<_>, Vec<_>) = groups.into_iter().partition(|(_, g)| big_enough(g));
    shown.sort_by(|a, b| b.1.len().cmp(&a.1.len()).then(a.0.cmp(&b.0)));
    let mut rest: Group = small.into_iter().flat_map(|(_, g)| g).collect();
    while !rest.is_empty() && !big_enough(&rest) {
        rest.extend(shown.pop()?.1);
    }
    (!shown.is_empty()).then_some((shown, rest))
}

fn percent(part: usize, whole: usize) -> u32 {
    (part as f64 * 100.0 / whole.max(1) as f64).round() as u32
}

/// An ending's cause in words; an unfinished game has none.
fn ending_label(content: &Content, cause: Option<&str>) -> String {
    let Some(cause) = cause else {
        return "Left before the end".into();
    };
    match cause.split_once(':') {
        Some(("collapse", meter)) => {
            let name = content.meters().find(|m| m.id == meter);
            match name {
                Some(m) => format!("Forced out: {}", m.name),
                None => "Forced out".into(),
            }
        }
        Some(("lost_election", _)) => "Lost an election".into(),
        Some(("scenario", "failed")) => "Missed the scenario's goal".into(),
        Some(("scenario", _)) => "Met the scenario's goal".into(),
        _ => match cause {
            "cabinet_collapse" => "The cabinet walked out".into(),
            "retired" => "Retired after serving in full".into(),
            "opposition" => "Finished in opposition".into(),
            _ => "Another way".into(),
        },
    }
}

/// The public totals of these games, all of which may be counted.
pub fn totals(content: &Content, games: &[Played]) -> PublicStats {
    let mut ids: BTreeMap<&str, usize> = BTreeMap::new();
    for g in games {
        let next = ids.len();
        ids.entry(&g.install).or_insert(next);
    }
    let key = |n: usize| (ids[games[n].install.as_str()], n);
    let all: Group = (0..games.len()).map(key).collect();
    if !big_enough(&all) {
        return PublicStats::default();
    }

    // Unfinished games are a group of their own, so the lump rule covers
    // them: games minus endings never gives a small number away.
    let mut endings: BTreeMap<String, Group> = BTreeMap::new();
    for (n, g) in games.iter().enumerate() {
        let label = ending_label(content, g.cause.as_deref());
        endings.entry(label).or_default().insert(key(n));
    }
    let endings = hide_small(endings).map_or(Vec::new(), |(shown, rest)| {
        let mut out: Vec<Share> = shown
            .into_iter()
            .map(|(label, g)| Share {
                label,
                percent: percent(g.len(), games.len()),
            })
            .collect();
        if !rest.is_empty() {
            out.push(Share {
                label: "Other".into(),
                percent: percent(rest.len(), games.len()),
            });
        }
        out
    });

    let finished: Group = (0..games.len())
        .filter(|n| games[*n].cause.is_some())
        .map(key)
        .collect();
    let average_months = big_enough(&finished).then(|| {
        let sum: u64 = finished.iter().map(|(_, n)| games[*n].months as u64).sum();
        (sum as f64 / finished.len() as f64).round() as u32
    });

    // dilemma -> option label -> the games whose first pick it was.
    let mut picks: BTreeMap<&str, BTreeMap<String, Group>> = BTreeMap::new();
    for (n, g) in games.iter().enumerate() {
        let mut seen = BTreeSet::new();
        for p in &g.picks {
            if seen.insert(p.dilemma.as_str()) {
                let options = picks.entry(&p.dilemma).or_default();
                options.entry(p.label.clone()).or_default().insert(key(n));
            }
        }
    }
    let mut dilemmas: Vec<(usize, PublicDilemma)> = Vec::new();
    for d in &content.dilemmas {
        // A secret briefing or option would be spoiled, and a name still to
        // be filled in reads badly outside a game.
        let private = d.classified.is_some()
            || d.options.iter().any(|o| o.secret || o.label.contains('{'))
            || d.title.contains('{');
        let Some(options) = picks.remove(d.id.as_str()).filter(|_| !private) else {
            continue;
        };
        let faced: Group = options.values().flatten().copied().collect();
        let known = |l: &str| d.options.iter().any(|o| o.label == l);
        let Some((shown, _)) = hide_small(options).filter(|(s, _)| s.iter().all(|(l, _)| known(l)))
        else {
            continue;
        };
        let share = |(label, g): &(String, Group)| Share {
            label: label.clone(),
            percent: percent(g.len(), faced.len()),
        };
        dilemmas.push((
            faced.len(),
            PublicDilemma {
                title: d.title.clone(),
                most: share(&shown[0]),
                // Only when every option can be shown is the last one known
                // to be the least popular.
                least: (shown.len() == d.options.len() && shown.len() > 1)
                    .then(|| share(&shown[shown.len() - 1])),
            },
        ));
    }
    // The best known are those most games faced; ties keep content order.
    dilemmas.sort_by_key(|(faced, _)| std::cmp::Reverse(*faced));
    dilemmas.truncate(MAX_DILEMMAS);

    PublicStats {
        games: Some(games.len()),
        endings,
        average_months,
        dilemmas: dilemmas.into_iter().map(|(_, d)| d).collect(),
    }
}

/// Which releases carry the notice, from git.
#[derive(Default)]
struct Releases {
    /// Git ref -> may games on it count?
    known: BTreeMap<String, bool>,
    /// The content of every release from before the notice.
    old_content: Option<BTreeSet<String>>,
}

impl Releases {
    fn has_notice(git_ref: &str) -> bool {
        git(&[
            "show",
            "--end-of-options",
            &format!("{git_ref}:docs/PRIVACY.md"),
        ])
        .is_some_and(|t| t.lines().any(|l| l.trim_end() == NOTICE))
    }

    /// `git_ref` carries the notice, and its content is new since the last
    /// release that didn't. A save only loads on the content it was started
    /// with, so a game on it can't have begun on an older release.
    fn counts(&mut self, git_ref: &str) -> bool {
        if let Some(k) = self.known.get(git_ref) {
            return *k;
        }
        let old = self.old_content.get_or_insert_with(|| {
            git(&["tag", "--list", "v*"])
                .unwrap_or_default()
                .lines()
                .filter(|t| !Self::has_notice(t))
                .filter_map(content_at_ref)
                .collect()
        });
        let ok = Self::has_notice(git_ref)
            && content_at_ref(git_ref).is_some_and(|tree| !old.contains(&tree));
        self.known.insert(git_ref.to_string(), ok);
        ok
    }
}

/// The public totals of the folder `pull` made.
pub fn from_folder(content: &Arc<Content>, dir: &Path) -> Result<PublicStats, String> {
    let mut releases = Releases::default();
    from_folder_where(content, dir, |version| {
        // Every ref the version names must agree, so a made-up mix of an
        // old tag and a new commit doesn't count.
        let refs = git_refs(version);
        !refs.is_empty() && refs.iter().all(|r| releases.counts(r))
    })
}

fn from_folder_where(
    content: &Arc<Content>,
    dir: &Path,
    mut counts: impl FnMut(&str) -> bool,
) -> Result<PublicStats, String> {
    let mut cache = BTreeMap::new();
    let games: Vec<Played> = list_games(dir, &mut BTreeMap::new())?
        .iter()
        // The timing file is sent only by "Share how I play"; a crash report
        // sends a replay alone.
        .filter(|g| g.timing_version.as_deref() == Some(&g.game_version))
        .filter(|g| counts(&g.game_version))
        .filter_map(|g| replay_game(content, &mut cache, g).ok())
        .collect();
    Ok(totals(content, &games))
}

/// Write the totals to `out`, unless the number of games has moved too
/// little since what's there. Returns whether the file changed.
pub fn write(stats: &PublicStats, out: &Path) -> Result<bool, String> {
    let old: PublicStats = match std::fs::read_to_string(out) {
        Ok(t) => serde_json::from_str(&t).map_err(|e| format!("{}: {e}", out.display()))?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => PublicStats::default(),
        Err(e) => return Err(format!("{}: {e}", out.display())),
    };
    let (was, is) = (old.games.unwrap_or(0), stats.games.unwrap_or(0));
    if out.exists() && was.abs_diff(is) < MIN_GAMES {
        return Ok(false);
    }
    let text = serde_json::to_string_pretty(stats).expect("totals serialise") + "\n";
    std::fs::write(out, text).map_err(|e| format!("{}: {e}", out.display()))?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::telemetry::{Pick, write_sample};

    fn content() -> Arc<Content> {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content");
        Arc::new(Content::load_dir(dir).unwrap())
    }

    fn temp(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("polsim-public-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    /// `n` games that ended this way, spread over `players` players.
    fn games(n: usize, players: usize, cause: Option<&str>) -> Vec<Played> {
        (0..n)
            .map(|i| Played {
                install: format!("player{}", i % players),
                cause: cause.map(str::to_string),
                months: 24,
                ..Played::default()
            })
            .collect()
    }

    fn group(n: usize, players: usize, from: usize) -> Group {
        (0..n).map(|i| (i % players, from + i)).collect()
    }

    #[test]
    fn nine_games_or_two_players_show_nothing() {
        let c = content();
        let none = PublicStats::default();
        assert_eq!(totals(&c, &[]), none);
        assert_eq!(totals(&c, &games(9, 9, Some("retired"))), none);
        assert_eq!(totals(&c, &games(50, 2, Some("retired"))), none);
        let s = totals(&c, &games(10, 3, Some("retired")));
        assert_eq!(s.games, Some(10));
        assert_eq!(s.average_months, Some(24));
        assert_eq!(s.endings.len(), 1);
        assert_eq!(s.endings[0].percent, 100);
    }

    #[test]
    fn a_small_remainder_takes_the_next_group_with_it() {
        let g = |list: &[(&str, Group)]| {
            list.iter()
                .map(|(l, g)| (l.to_string(), g.clone()))
                .collect::<BTreeMap<_, _>>()
        };
        // 30, 12 and 4: hiding only the 4 would give it away.
        let (shown, rest) = hide_small(g(&[
            ("a", group(30, 5, 0)),
            ("b", group(12, 5, 100)),
            ("c", group(4, 4, 200)),
        ]))
        .unwrap();
        assert_eq!(shown.len(), 1);
        assert_eq!(rest.len(), 16);
        // Two small ones that are big enough together leave the rest be.
        let (shown, rest) = hide_small(g(&[
            ("a", group(30, 5, 0)),
            ("b", group(6, 5, 100)),
            ("c", group(7, 4, 200)),
        ]))
        .unwrap();
        assert_eq!((shown.len(), rest.len()), (1, 13));
        // Nothing hidden, nothing lumped.
        let (shown, rest) =
            hide_small(g(&[("a", group(30, 5, 0)), ("b", group(12, 5, 100))])).unwrap();
        assert_eq!((shown.len(), rest.len()), (2, 0));
        // 40 and 3: showing the 40 would show the 3.
        assert!(hide_small(g(&[("a", group(40, 5, 0)), ("b", group(3, 3, 100))])).is_none());
        // Twenty games by two players are hidden however many there are.
        assert!(hide_small(g(&[("a", group(20, 2, 0))])).is_none());
    }

    /// Every percentage shown, and what they leave over, stands for enough
    /// games, unfinished ones included.
    #[test]
    fn endings_never_leave_a_small_remainder() {
        let c = content();
        let mut all = games(20, 6, Some("retired"));
        all.extend(games(11, 6, Some("cabinet_collapse")));
        all.extend(games(3, 3, None));
        let s = totals(&c, &all);
        let labels: Vec<&str> = s.endings.iter().map(|e| e.label.as_str()).collect();
        assert_eq!(labels, ["Retired after serving in full", "Other"]);
        assert_eq!(s.endings[1].percent, percent(14, 34));
    }

    #[test]
    fn dilemmas_show_the_ends_only_when_safe() {
        let c = content();
        let d = c
            .dilemmas
            .iter()
            .find(|d| {
                d.options.len() == 3
                    && d.classified.is_none()
                    && !d.title.contains('{')
                    && d.options
                        .iter()
                        .all(|o| !o.secret && !o.label.contains('{'))
            })
            .unwrap();
        let deal = |counts: [usize; 3]| {
            let mut all = Vec::new();
            for (o, n) in counts.into_iter().enumerate() {
                for mut g in games(n, 5, Some("retired")) {
                    // A second pick in the same game doesn't count twice.
                    for option in [o, 0] {
                        g.picks.push(Pick {
                            dilemma: d.id.clone(),
                            label: d.options[option].label.clone(),
                            lean: 0,
                            term: 1,
                        });
                    }
                    all.push(g);
                }
            }
            totals(&c, &all).dilemmas
        };
        let shown = deal([30, 20, 10]);
        assert_eq!(shown[0].title, d.title);
        assert_eq!(shown[0].most.percent, 50);
        assert_eq!(shown[0].least.as_ref().unwrap().percent, 17);
        // Two options too small on their own: the top one only.
        let shown = deal([30, 6, 6]);
        assert_eq!(shown[0].most.label, d.options[0].label);
        assert_eq!(shown[0].least, None);
        // A lone small option hides the dilemma, or the next one up.
        assert!(deal([30, 4, 0]).is_empty());
        assert_eq!(deal([30, 12, 4])[0].least, None);
        assert!(deal([4, 2, 3]).is_empty());
    }

    /// End to end over a folder: only counted versions, and never a replay
    /// that came without timings (a crash report's).
    #[test]
    fn only_games_shared_on_a_counted_version() {
        let c = content();
        let d = temp("folder");
        write_sample(&c, 24, 1, &d).unwrap();
        let count = |f: &dyn Fn(&str) -> bool| from_folder_where(&c, &d, f).unwrap().games;
        assert_eq!(count(&|v| v == "sample"), Some(24));
        assert_eq!(count(&|_| false), None);
        // The real rule: "sample" names no release.
        assert_eq!(from_folder(&c, &d).unwrap(), PublicStats::default());
        for install in std::fs::read_dir(&d).unwrap() {
            for f in std::fs::read_dir(install.unwrap().path()).unwrap() {
                let p = f.unwrap().path();
                if p.to_string_lossy().ends_with(".timing.json") {
                    std::fs::remove_file(p).unwrap();
                }
            }
        }
        assert_eq!(count(&|_| true), None);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_small_change_is_not_published() {
        let d = temp("write");
        std::fs::create_dir_all(&d).unwrap();
        let out = d.join("play-stats.json");
        let with = |games: Option<usize>| PublicStats {
            games,
            ..PublicStats::default()
        };
        assert!(write(&with(None), &out).unwrap());
        assert!(!write(&with(None), &out).unwrap());
        assert!(write(&with(Some(12)), &out).unwrap());
        assert!(!write(&with(Some(13)), &out).unwrap());
        assert!(!write(&with(Some(21)), &out).unwrap());
        assert!(write(&with(Some(22)), &out).unwrap());
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// The notice the rule looks for is in the page players see, and the
    /// numbers it promises are the ones used here.
    #[test]
    fn the_privacy_page_carries_the_notice() {
        let page = include_str!("../../../docs/PRIVACY.md");
        assert!(page.lines().any(|l| l == NOTICE));
        let flat = page.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(flat.contains(&format!(
            "fewer than {MIN_GAMES} games, or from fewer than {MIN_PLAYERS} players"
        )));
    }

    /// The committed file parses, so the site builds from the same shape.
    #[test]
    fn the_sites_file_is_valid() {
        let text = include_str!("../../../site/data/play-stats.json");
        let s: PublicStats = serde_json::from_str(text).unwrap();
        assert!(s.games.is_none_or(|n| n >= MIN_GAMES));
    }
}
