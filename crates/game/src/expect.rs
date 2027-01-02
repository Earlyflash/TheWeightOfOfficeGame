//! What a screenshot run means to show: `--report-page` and `--expect`.
//! `scripts/ui-walk.sh` reaches its screens by seed, and new content moves
//! where a seed leads (#548). A run that lands anywhere else prints a line
//! starting "Error:", which fails the walk, and `--find-seed` looks for a
//! seed that lands there again.

use crate::widgets::ReportPage;
use crate::{LeaderApp, Screen};
use sim::Game;

/// `--find-seed` gives up after this many seeds.
const SEEDS: u64 = 5_000;

/// `--expect WHAT`: something that must be so once autoplay stops.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Expect {
    /// `dilemma:ID`: this dilemma is on the desk.
    Dilemma(String),
    /// `raid:ID`: this dilemma is on the desk, with an option that takes the
    /// great project's money (#578).
    Raid(String),
    /// `papers:N`: the desk has this many papers to choose from (#568).
    Papers(usize),
    /// `crisis:N`: a crisis is running, with this many of its papers decided
    /// (#570).
    Crisis(usize),
    /// `warning`: a dilemma is on the desk, and a minister warns that a
    /// meter is one bad decision from its fail line.
    Warning,
    /// `record`: the truth of a conflicting briefing has come out, so its
    /// ministers have a track record (#210).
    Record,
    /// `kept`: the last decision was on a secret briefing, and the country
    /// doesn't know why (#632).
    Kept,
    /// `revealed`: the reason for one has just come out.
    Revealed,
    /// `government`: a hung parliament is waiting for a deal.
    Government,
    /// `budget`: the year's budget is still to be set (`--budget`, #203).
    Budget,
    /// `independent`: the by-election just held cost you your majority
    /// (#242).
    Independent,
    /// `questions`: the chamber is sitting (`--questions`, #208).
    Questions,
    /// `hearing`: the inquiry sits this evening (`--inquiry`, #727).
    Hearing,
    /// `hearing:ID`: and it asks about this dilemma.
    HearingAbout(String),
    /// `proved:note|out|witness|record`: the last answer given to it was
    /// proved wrong by this.
    Proved(sim::Proof),
    /// `projects`: the great projects are laid out to choose from (#578).
    Projects,
    /// `over`: the game has ended.
    Over,
    /// `win`: it has ended well.
    Win,
    /// Not one of the above (a typo), which nothing can meet.
    Unknown(String),
}

impl Expect {
    pub(crate) fn parse(s: &str) -> Expect {
        match s {
            "warning" => Expect::Warning,
            "record" => Expect::Record,
            "kept" => Expect::Kept,
            "revealed" => Expect::Revealed,
            "government" => Expect::Government,
            "budget" => Expect::Budget,
            "questions" => Expect::Questions,
            "hearing" => Expect::Hearing,
            "proved:note" => Expect::Proved(sim::Proof::Note),
            "proved:out" => Expect::Proved(sim::Proof::Out),
            "proved:witness" => Expect::Proved(sim::Proof::Witness),
            "proved:record" => Expect::Proved(sim::Proof::Record),
            "independent" => Expect::Independent,
            "projects" => Expect::Projects,
            "over" => Expect::Over,
            "win" => Expect::Win,
            _ if s.starts_with("hearing:") => Expect::HearingAbout(s[8..].into()),
            _ if s.starts_with("raid:") => Expect::Raid(s[5..].into()),
            _ => {
                let papers = s.strip_prefix("papers:").and_then(|n| n.parse().ok());
                let crisis = s.strip_prefix("crisis:").and_then(|n| n.parse().ok());
                match (s.strip_prefix("dilemma:"), papers, crisis) {
                    (Some(id), ..) => Expect::Dilemma(id.into()),
                    (_, Some(n), _) => Expect::Papers(n),
                    (.., Some(n)) => Expect::Crisis(n),
                    _ => Expect::Unknown(s.into()),
                }
            }
        }
    }

    /// Why this isn't so, or `None` when it is.
    fn unmet(&self, game: &Game) -> Option<String> {
        let desk = || {
            if game.is_over() {
                "the game is over".to_string()
            } else if game.forming_government().is_some() {
                "a government is being formed".to_string()
            } else {
                match game.current_dilemma() {
                    Some(d) => format!("the desk has {}", d.id),
                    None => "the desk is empty".to_string(),
                }
            }
        };
        let playing = !game.is_over() && game.forming_government().is_none();
        let current = game.current_dilemma().filter(|_| playing);
        let sits = (game.state.inquiry.as_ref()).filter(|i| i.turn == game.state.turn);
        let (met, what) = match self {
            Expect::Dilemma(id) => (
                current.is_some_and(|d| d.id == *id),
                format!("--expect dilemma:{id}"),
            ),
            Expect::Raid(id) => (
                current.is_some_and(|d| d.id == *id)
                    && game
                        .available_options()
                        .iter()
                        .any(|(_, c)| c.raids_project),
                format!("--expect raid:{id}"),
            ),
            Expect::Papers(n) => (
                current.is_some() && game.papers().len() == *n,
                format!("--expect papers:{n}"),
            ),
            Expect::Crisis(n) => (
                current.is_some()
                    && game
                        .crisis()
                        .is_some_and(|(_, run)| run.sittings.len() == *n),
                format!("--expect crisis:{n}"),
            ),
            Expect::Warning => (
                current.is_some() && !game.meters_in_danger().is_empty(),
                "--expect warning".into(),
            ),
            Expect::Record => (
                game.state.conflicts.iter().any(|c| c.settled),
                "--expect record".into(),
            ),
            Expect::Kept => {
                let last = game.state.history.last();
                let kept = |o: &&sim::game::Origin| {
                    (game.state.kept.iter()).any(|k| k.origin == **o && !k.out)
                };
                (last.filter(kept).is_some(), "--expect kept".into())
            }
            Expect::Revealed => (
                (game.state.kept.iter()).any(|k| k.out && k.due == Some(game.state.turn)),
                "--expect revealed".into(),
            ),
            Expect::Government => (
                game.forming_government().is_some(),
                "--expect government".into(),
            ),
            Expect::Budget => (game.budget_due(), "--expect budget".into()),
            Expect::Questions => (
                game.question().is_some() || !game.asked_today().is_empty(),
                "--expect questions".into(),
            ),
            Expect::Hearing => (sits.is_some(), "--expect hearing".into()),
            Expect::HearingAbout(id) => (
                sits.is_some_and(|i| i.origin.dilemma == *id),
                format!("--expect hearing:{id}"),
            ),
            Expect::Proved(by) => (
                sits.and_then(|i| i.given.last()?.proved) == Some(*by),
                format!("--expect proved:{by:?}").to_lowercase(),
            ),
            Expect::Independent => (
                (game.state.byelections.last())
                    .is_some_and(|b| b.independent && b.turn + 1 == game.state.turn),
                "--expect independent".into(),
            ),
            Expect::Projects => (game.project_due(), "--expect projects".into()),
            Expect::Over => (game.is_over(), "--expect over".into()),
            Expect::Win => (
                game.state.ending.as_ref().is_some_and(|e| e.is_win()),
                "--expect win".into(),
            ),
            Expect::Unknown(s) => return Some(format!("--expect {s}: no such expectation")),
        };
        let found = match self {
            Expect::Warning if current.is_some() => "no minister has a warning".into(),
            Expect::Crisis(_) if current.is_some() => "no crisis has got that far".into(),
            Expect::Hearing | Expect::HearingAbout(_) => sits.map_or_else(
                || "no inquiry sits".into(),
                |i| format!("the inquiry asks about {}", i.origin.dilemma),
            ),
            Expect::Proved(_) => "nothing of the kind was shown".into(),
            Expect::Record => "no conflicting briefing has been settled".into(),
            Expect::Kept => "the last decision had no secret reason".into(),
            Expect::Revealed => "no secret reason has just come out".into(),
            Expect::Win if game.is_over() => "the game was lost".into(),
            _ => desk(),
        };
        (!met).then(|| format!("{what}: {found}"))
    }
}

/// `--report-page NAME` as it was asked for: the page, or a name no page has.
pub(crate) fn parse_page(name: &str) -> Result<ReportPage, String> {
    ReportPage::parse(name).ok_or_else(|| name.to_string())
}

/// Why the report on screen can't open at `page`, or `None` when it can.
fn page_unmet(page: &Result<ReportPage, String>, game: &Game, screen: &Screen) -> Option<String> {
    match (page, screen) {
        (Err(name), _) => Some(format!("--report-page {name}: no such page")),
        (Ok(p), Screen::Report(r)) if ReportPage::shown(game, r).contains(p) => None,
        (Ok(p), Screen::Report(_)) => {
            Some(format!("--report-page {}: this report has none", p.name()))
        }
        (Ok(p), _) => Some(format!("--report-page {}: no report is open", p.name())),
    }
}

impl LeaderApp {
    /// What this run was asked to show and doesn't, each with the seed and
    /// turn it got to.
    fn unmet(&self) -> Vec<String> {
        let (page, expect) = (&self.args.report_page, &self.args.expect);
        let Some(game) = &self.game else {
            let asked = page.is_some() || !expect.is_empty();
            return asked
                .then(|| "--expect, --report-page: no game was played".into())
                .into_iter()
                .collect();
        };
        let page = page
            .as_ref()
            .and_then(|p| page_unmet(p, game, &self.screen));
        page.into_iter()
            .chain(expect.iter().filter_map(|e| e.unmet(game)))
            .map(|why| at(game, &why))
            .collect()
    }

    /// Print what this run was asked to show and doesn't. The UI walk fails
    /// on a line starting "Error:".
    pub(crate) fn check_expected(&self) {
        for why in self.unmet() {
            eprintln!("Error: {why}");
        }
    }

    /// `--find-seed`: play the same run from `--seed` (or 0) up, print the
    /// first seed that shows what was asked for, and exit.
    pub(crate) fn find_seed(&mut self) -> ! {
        let first = self.args.seed.unwrap_or(0);
        for seed in first..first.saturating_add(SEEDS) {
            self.seed = seed;
            self.start_autorun();
            if self.autoplay().is_empty() && self.unmet().is_empty() {
                println!("seed {seed}");
                std::process::exit(0);
            }
        }
        eprintln!("--find-seed: none of the {SEEDS} seeds from {first} shows that");
        std::process::exit(3);
    }
}

/// `why`, with where the run got to.
pub(crate) fn at(game: &Game, why: &str) -> String {
    format!(
        "{why} (seed {}, turn {}; --find-seed finds another)",
        game.state.seed, game.state.turn
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::Content;
    use std::sync::Arc;

    fn game() -> Game {
        let dir = sim::find_content_dir().expect("content dir");
        Game::new(Arc::new(Content::load_dir(dir).expect("content loads")), 3)
    }

    #[test]
    fn another_dilemma_is_an_error() {
        let g = game();
        let here = g.current_dilemma().expect("a first dilemma").id.clone();
        assert_eq!(Expect::parse(&format!("dilemma:{here}")).unmet(&g), None);
        let why = Expect::parse("dilemma:elsewhere").unmet(&g);
        let want = format!("--expect dilemma:elsewhere: the desk has {here}");
        assert_eq!(why, Some(want));
        assert_eq!(at(&g, "x"), "x (seed 3, turn 0; --find-seed finds another)");
    }

    #[test]
    fn a_new_game_meets_only_the_budget() {
        let g = game();
        assert_eq!(Expect::parse("budget").unmet(&g), None);
        for what in [
            "papers:2",
            "crisis:0",
            "warning",
            "record",
            "kept",
            "revealed",
            "government",
            "hearing",
            "hearing:fever",
            "proved:note",
            "over",
            "win",
            "typo",
        ] {
            assert!(Expect::parse(what).unmet(&g).is_some(), "{what}");
        }
    }

    #[test]
    fn a_warning_and_an_ending_are_seen() {
        let mut g = game();
        let meter = g.content.meters().find(|m| m.fail_below.is_some());
        let meter = meter.expect("a meter that can fail").clone();
        let line = meter.fail_below.expect("a fail line");
        g.state.values.insert(meter.id.clone(), line + 1);
        assert_eq!(Expect::Warning.unmet(&g), None);
        g.state.ending = Some(sim::Ending::Retired { terms: 2 });
        assert_eq!(Expect::Over.unmet(&g), None);
        assert_eq!(Expect::Win.unmet(&g), None);
        assert!(Expect::Warning.unmet(&g).is_some());
    }

    #[test]
    fn a_page_the_report_lacks_is_an_error() {
        let g = game();
        let report = Screen::Report(Box::default());
        assert_eq!(page_unmet(&parse_page("front"), &g, &report), None);
        for page in ["memo", "note", "resignation", "appointment", "typo"] {
            let why = page_unmet(&parse_page(page), &g, &report);
            assert!(why.is_some_and(|w| w.contains(page)), "{page}");
        }
        // Nor can it open on a screen that isn't a report.
        assert!(page_unmet(&parse_page("front"), &g, &Screen::Playing).is_some());
    }
}
