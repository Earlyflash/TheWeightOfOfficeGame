//! The player's record across games: their best result in each scenario
//! (#442), which decides what "Choose your start" has unlocked, and the
//! endings, dilemmas and career figures on "Your record" (#80). Kept in a
//! small `profile.json` next to the save. The sim never sees it.
//!
//! Automated runs neither read nor write it unless `LEADER_SAVE_DIR` points
//! them somewhere harmless, like the settings.

use crate::LeaderApp;
use crate::seeds::{self, Score};
use serde::{Deserialize, Serialize};
use sim::own_memoir::{Shelved, publish};
use sim::{Content, Game, Inheritance, Memoir, Reward, Scenario, ScenarioResult, Unlocks};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Arc;

const FILE: &str = "profile.json";

/// How many finished games are kept to compare.
pub(crate) const RUNS: usize = 8;

/// Everything in the file. Missing keys take their defaults, so new ones
/// never break an old profile.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Profile {
    /// Scenario id -> how it went.
    scenarios: BTreeMap<String, Record>,
    /// How a game ended (`Ending::cause`) -> how many did.
    pub(crate) endings: BTreeMap<String, u32>,
    /// Dilemma id -> what became of it.
    pub(crate) dilemmas: BTreeMap<String, Met>,
    pub(crate) career: Career,
    /// Daily challenges started, by date (`YYYY-MM-DD`) -> the best score,
    /// once one was finished (#83).
    pub(crate) daily: BTreeMap<String, Option<u32>>,
    /// The last [`RUNS`] games finished, oldest first (#82).
    pub(crate) runs: Vec<Run>,
}

/// A finished game in outline, to set beside others.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Run {
    pub(crate) seed: u64,
    pub(crate) scenario: Option<String>,
    /// How it ended (`Ending::cause`), and the day (UTC, `YYYY-MM-DD`).
    pub(crate) ending: String,
    pub(crate) date: String,
    /// Months in office.
    pub(crate) months: u32,
    /// The average lean of a decision, -3 to 3.
    pub(crate) lean: f32,
    /// The projected vote at each turn, 0 to 100.
    pub(crate) vote: Vec<f32>,
    /// Meter id -> its value at the end.
    pub(crate) meters: BTreeMap<String, i32>,
    /// The country it left, for a later career to take over (#573).
    pub(crate) left: Option<Inheritance>,
    /// The country it took over, if it followed another career.
    pub(crate) began: Option<Inheritance>,
    /// The player's own book about it (#627), if they wrote one.
    pub(crate) memoir: Option<Memoir>,
}

impl Run {
    /// The country it left has its memoirs on the shelf.
    fn shelve(&mut self) {
        if let Some(left) = &mut self.left {
            left.memoir = self.memoir.as_ref().map(|b| Shelved {
                title: b.title.clone(),
                line: b.line.clone(),
            });
        }
    }

    /// Whether this is `game`. Its last point is left out: going on into
    /// opposition replaces it.
    pub(crate) fn is(&self, game: &Game) -> bool {
        let trend = &game.state.trend;
        let before = self.vote.len().saturating_sub(1);
        self.seed == game.state.seed
            && before < trend.len()
            && (self.vote[..before].iter().zip(trend)).all(|(v, s)| *v == s.vote)
    }
}

/// One dilemma, across every finished game.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Met {
    /// Games it came up in.
    pub(crate) games: u32,
    /// Option label, as the content has it -> games in which you picked it.
    /// Your deputy's picks are not yours.
    pub(crate) picks: BTreeMap<String, u32>,
}

/// Running totals over every finished game.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Career {
    pub(crate) played: u32,
    pub(crate) won: u32,
    pub(crate) decisions: u32,
    /// The sum of every decision's lean.
    pub(crate) lean: i64,
    /// Minister's name -> times they walked out on you.
    pub(crate) resigned: BTreeMap<String, u32>,
    /// Your best share of the vote at an election, 0 to 100.
    pub(crate) best_vote: Option<f32>,
}

impl Career {
    /// Your average lean per decision, once you have taken one.
    pub(crate) fn average_lean(&self) -> Option<f32> {
        (self.decisions > 0).then_some(self.lean as f32 / self.decisions as f32)
    }

    /// Who has walked out most often; the first by name when tied.
    pub(crate) fn most_resigned(&self) -> Option<(&str, u32)> {
        self.resigned
            .iter()
            .rev()
            .max_by_key(|(_, n)| **n)
            .map(|(name, n)| (name.as_str(), *n))
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Record {
    pub(crate) best: ScenarioResult,
    /// The day the goal was first met (UTC, `YYYY-MM-DD`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) first_beaten: Option<String>,
}

/// What a finished game added to the profile, for the game-over card.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct News {
    pub(crate) best: ScenarioResult,
    /// Ids of the scenarios it opened, in picker order.
    pub(crate) unlocked: Vec<String>,
    /// The ministers and dilemmas it adds to later games (#444).
    pub(crate) rewards: Vec<Reward>,
}

impl Profile {
    /// The profile in `dir`, or an empty one. A file that can't be read as
    /// one is set aside rather than overwritten by the next result.
    pub(crate) fn load_from(dir: &Path) -> Self {
        let path = dir.join(FILE);
        let Ok(text) = std::fs::read_to_string(&path) else {
            return Profile::default();
        };
        let read = serde_json::from_str(&text).map(Profile::migrated);
        read.unwrap_or_else(|e| {
            let aside = path.with_extension("json.bad");
            eprintln!("{FILE}: {e}; starting afresh, old file kept as {aside:?}");
            let _ = std::fs::rename(&path, aside);
            Profile::default()
        })
    }

    /// Voter types that were renamed (#233) keep their final numbers in the
    /// games you compare.
    fn migrated(mut self) -> Self {
        for run in &mut self.runs {
            for (old, new) in [("rural", "farmers"), ("progressives", "young")] {
                if let Some(v) = run.meters.remove(old) {
                    run.meters.entry(new.into()).or_insert(v);
                }
            }
        }
        self
    }

    pub(crate) fn save_to(&self, dir: &Path) {
        let result = serde_json::to_string_pretty(self)
            .map_err(std::io::Error::other)
            .and_then(|text| {
                std::fs::create_dir_all(dir)?;
                // Write then rename, so a crash never leaves half a file.
                let path = dir.join(FILE);
                let tmp = path.with_extension("json.tmp");
                std::fs::write(&tmp, text)?;
                std::fs::rename(&tmp, &path)
            });
        if let Err(e) = result {
            eprintln!("could not save {FILE}: {e}");
        }
    }

    pub(crate) fn record(&self, id: &str) -> Option<&Record> {
        self.scenarios.get(id)
    }

    /// Whether the player has earned the right to start `sc`.
    pub(crate) fn unlocked(&self, sc: &Scenario) -> bool {
        sc.unlocked(|id| self.record(id).map(|r| r.best))
    }

    /// The extra content the player's wins have opened, for a new game.
    pub(crate) fn unlocks(&self, content: &Content) -> Unlocks {
        content.unlocks(|id| self.record(id).map(|r| r.best))
    }

    /// Add a finished game. `content` is the content as shipped: the game's
    /// own may have your leader's name written into its options.
    ///
    /// A game that went on into opposition was already counted when you lost
    /// the election, so its second ending only adds that ending and the
    /// dilemma that led to it.
    pub(crate) fn add_game(&mut self, game: &Game, content: &Content) {
        let st = &game.state;
        let Some(ending) = &st.ending else { return };
        *self.endings.entry(ending.cause()).or_default() += 1;

        let opposition = &game.content.world.election.opposition;
        let sequel = opposition.as_ref().filter(|_| st.opposition);
        let counts = |id: &str| sequel.is_none_or(|o| o.dilemma == id);
        // Dilemmas from player packs (#628) have no page to go on.
        let ours = |id: &str| content.dilemma(id).is_some();
        for id in st.seen.keys().filter(|id| counts(id) && ours(id)) {
            self.dilemmas.entry(id.clone()).or_default().games += 1;
        }
        // Once per game, however often a dilemma came round.
        let picks: BTreeSet<(&str, &str)> = st
            .history
            .iter()
            .filter(|o| !o.deputy && counts(&o.dilemma))
            .filter_map(|o| {
                let played = &game.content.dilemma(&o.dilemma)?.options;
                let n = played.iter().position(|c| c.label == o.choice)?;
                let shipped = content.dilemma(&o.dilemma)?.options.get(n)?;
                Some((o.dilemma.as_str(), shipped.label.as_str()))
            })
            .collect();
        for (id, label) in picks {
            let met = self.dilemmas.entry(id.to_string()).or_default();
            *met.picks.entry(label.to_string()).or_default() += 1;
        }
        if sequel.is_some() {
            return;
        }

        let c = &mut self.career;
        c.played += 1;
        c.won += u32::from(ending.is_win());
        c.decisions += game.decisions_taken() as u32;
        c.lean += i64::from(st.lean_total);
        for name in game.resigned_names() {
            *c.resigned.entry(name).or_default() += 1;
        }
        for el in &st.elections {
            c.best_vote = Some(c.best_vote.map_or(el.share, |b| b.max(el.share)));
        }
    }

    /// `game`, if it is one of those kept.
    pub(crate) fn run_of(&self, game: &Game) -> Option<&Run> {
        self.runs.iter().rev().find(|r| r.is(game))
    }

    /// Keep the memoirs written about `game`, where a later career finds
    /// them too. Returns whether the game is still kept.
    pub(crate) fn shelve(&mut self, game: &Game, book: Memoir) -> bool {
        let Some(run) = self.runs.iter_mut().rev().find(|r| r.is(game)) else {
            return false;
        };
        run.memoir = Some(book);
        run.shelve();
        true
    }

    /// Keep a finished game to compare with later ones. One that went on
    /// into opposition is already there.
    pub(crate) fn keep_run(&mut self, game: &Game, today: &str) {
        let st = &game.state;
        let Some(ending) = &st.ending else { return };
        if st.opposition {
            // What it leaves is how things stand now.
            if let Some(run) = self.runs.iter_mut().rev().find(|r| r.is(game)) {
                run.left = Inheritance::of(game);
                run.shelve();
            }
            return;
        }
        self.runs.push(Run {
            seed: st.seed,
            scenario: game.content.active_scenario().map(|s| s.id.clone()),
            ending: ending.cause(),
            date: today.to_string(),
            months: game.month(),
            lean: game.lean(),
            vote: st.trend.iter().map(|s| s.vote).collect(),
            meters: (st.trend.last()).map_or_else(BTreeMap::new, |s| s.values.clone()),
            left: Inheritance::of(game),
            began: st.inheritance.clone(),
            memoir: None,
        });
        let spare = self.runs.len().saturating_sub(RUNS);
        self.runs.drain(..spare);
    }

    /// The game (by place in `runs`) that game `n` followed on from, while
    /// it is still kept.
    pub(crate) fn followed(&self, n: usize) -> Option<usize> {
        let began = self.runs.get(n)?.began.as_ref()?;
        (self.runs[..n].iter()).rposition(|r| r.left.as_ref() == Some(began))
    }

    /// Keep a finished daily challenge's score if it is that day's best.
    pub(crate) fn finish_daily(&mut self, game: &Game) {
        let date = seeds::daily_of(self, game).map(str::to_string);
        if let (Some(date), Some(score)) = (date, Score::of(game)) {
            let best = self.daily.entry(date).or_default();
            *best = (*best).max(Some(score.points()));
        }
    }

    /// Note how scenario `id` went. Returns what's new when that beats the
    /// player's best; a missed goal is remembered but is never news.
    pub(crate) fn finish(
        &mut self,
        scenarios: &[Scenario],
        id: &str,
        result: ScenarioResult,
        today: &str,
    ) -> Option<News> {
        if self.record(id).is_some_and(|r| r.best >= result) {
            return None;
        }
        let shut: Vec<&Scenario> = scenarios.iter().filter(|s| !self.unlocked(s)).collect();
        let beaten = result > ScenarioResult::Failed;
        let first = self.record(id).and_then(|r| r.first_beaten.clone());
        let record = Record {
            best: result,
            first_beaten: first.or_else(|| beaten.then(|| today.to_string())),
        };
        self.scenarios.insert(id.to_string(), record);
        beaten.then(|| News {
            best: result,
            unlocked: shut
                .into_iter()
                .filter(|s| self.unlocked(s))
                .map(|s| s.id.clone())
                .collect(),
            rewards: Vec::new(),
        })
    }
}

impl LeaderApp {
    /// Read the profile at startup.
    pub(crate) fn load_profile(&mut self) {
        if self.saving_enabled()
            && let Some(dir) = crate::save::save_dir()
        {
            self.profile = Profile::load_from(&dir);
        }
    }

    /// Fill the profile with `n` games played out by the computer
    /// (`--past-games`), for screenshots of the comparison. With `--inherit`
    /// each takes over the country the one before left.
    pub(crate) fn invent_past_games(&mut self, n: u64) {
        let Some(mut content) = self.content.clone() else {
            return;
        };
        if self.args.leader {
            let leader = content.leader_choices.default_leader();
            content = Arc::new(content.with_leader(&leader));
        }
        for seed in 1..=n {
            let before = self.profile.runs.last().and_then(|r| r.left.clone());
            let game = play_out(&content, seed, before.filter(|_| self.args.inherit));
            self.profile.keep_run(&game, &crate::telemetry::today());
            if let Some(book) = publish(&game, &crate::screens::sample_memoir(&game)) {
                self.profile.shelve(&game, book);
            }
        }
    }

    /// The player published their memoirs of the game just ended.
    pub(crate) fn keep_memoir(&mut self, book: Memoir) {
        let Some(game) = &self.game else { return };
        if self.profile.shelve(game, book)
            && let Some(dir) = crate::save::save_dir()
            && self.saving_enabled()
        {
            self.profile.save_to(&dir);
        }
    }

    /// Whether `sc` can be started from "Choose your start".
    pub(crate) fn can_start(&self, sc: &Scenario) -> bool {
        self.args.unlock_all || self.profile.unlocked(sc)
    }

    /// The game just ended: add it to the player's record, and keep its
    /// scenario's result if it is their best. Safe to call again for the
    /// same ending.
    pub(crate) fn record_result(&mut self) {
        let (Some(game), Some(content), Some(dir)) =
            (&self.game, &self.content, crate::save::save_dir())
        else {
            return;
        };
        let before = self.profile.clone();
        let cause = game.state.ending.as_ref().map(|e| e.cause());
        if self.recorded != cause {
            self.profile.add_game(game, content);
            self.profile.finish_daily(game);
            self.profile.keep_run(game, &crate::telemetry::today());
            self.recorded = cause;
        }
        if let (Some(result), Some(sc)) = (earned(game), game.content.active_scenario()) {
            let today = crate::telemetry::today();
            let had = self.profile.unlocks(content);
            let news = self
                .profile
                .finish(&game.content.scenarios, &sc.id, result, &today);
            if let Some(mut news) = news {
                let now = self.profile.unlocks(content);
                news.rewards = (now.difference(&had))
                    .flat_map(|k| content.rewards(k))
                    .collect();
                self.news = Some(news);
            }
        }
        if self.profile != before {
            self.profile.save_to(&dir);
        }
    }

    /// Remember that the challenge for `date` was started, so its game is
    /// known for one when it ends, even after a restart.
    pub(crate) fn start_daily(&mut self, date: String) {
        self.profile.daily.entry(date).or_default();
        if self.saving_enabled()
            && let Some(dir) = crate::save::save_dir()
        {
            self.profile.save_to(&dir);
        }
    }

    /// Straight into scenario `id` with the leader who just finished.
    pub(crate) fn play_scenario(&mut self, id: &str) {
        let found = self
            .content
            .as_ref()
            .and_then(|c| c.scenarios.iter().position(|s| s.id == id));
        let Some(i) = found else { return };
        self.title.scenario = i;
        self.title.inherit = Default::default();
        let leader = self.game.as_ref().and_then(|g| g.content.leader.clone());
        self.new_game(leader.as_ref());
    }
}

/// The scenario result `game` earns: none with player packs in it (#628),
/// so they bring no medals or unlocks.
fn earned(game: &Game) -> Option<ScenarioResult> {
    game.scenario_result().filter(|_| !game.uses_packs())
}

/// Play `seed` to its end like `--autoplay --form-default`.
fn play_out(content: &Arc<Content>, seed: u64, before: Option<Inheritance>) -> Game {
    let fresh = || Game::new(Arc::clone(content), seed);
    let mut g = before
        .and_then(|i| Game::inheriting(Arc::clone(content), seed, None, i))
        .unwrap_or_else(fresh);
    for step in 0..200 {
        if g.is_over() {
            break;
        }
        if g.forming_government().is_some() {
            let deal = g.default_government();
            g.form_government(deal).unwrap();
            continue;
        }
        let opts = g.available_options();
        let pick = opts[step % opts.len()].0;
        g.choose(pick).unwrap();
    }
    g
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use ScenarioResult::{Failed, Gold, Met};
    use sim::UnlockAt;

    fn ladder() -> Vec<Scenario> {
        let rung = |id: &str, by: Option<&str>, unlock| Scenario {
            id: id.into(),
            unlocked_by: by.map(str::to_string),
            unlock,
            ..Scenario::default()
        };
        vec![
            rung("a", None, UnlockAt::Met),
            rung("b", Some("a"), UnlockAt::Met),
            rung("c", Some("a"), UnlockAt::Gold),
        ]
    }

    #[test]
    fn only_a_better_result_is_news() {
        let l = ladder();
        let mut p = Profile::default();
        assert!(p.unlocked(&l[0]) && !p.unlocked(&l[1]) && !p.unlocked(&l[2]));

        assert_eq!(p.finish(&l, "a", Failed, "2026-12-01"), None);
        assert_eq!(p.record("a").unwrap().first_beaten, None);
        assert!(!p.unlocked(&l[1]));

        let news = p.finish(&l, "a", Met, "2026-12-02").unwrap();
        assert_eq!((news.best, news.unlocked), (Met, vec!["b".to_string()]));
        assert_eq!(p.finish(&l, "a", Met, "2026-12-03"), None);
        assert_eq!(p.finish(&l, "a", Failed, "2026-12-03"), None);

        let news = p.finish(&l, "a", Gold, "2026-12-04").unwrap();
        assert_eq!((news.best, news.unlocked), (Gold, vec!["c".to_string()]));
        let r = p.record("a").unwrap();
        assert_eq!(r.best, Gold);
        assert_eq!(r.first_beaten.as_deref(), Some("2026-12-02"));
    }

    #[test]
    fn a_game_with_packs_earns_nothing_and_keeps_its_dilemmas_out_of_the_codex() {
        let c = Content::load_dir(sim::find_content_dir().expect("content dir")).unwrap();
        let pack = crate::packs::tests::example(&c);
        let goals = |s: &&Scenario| s.goal.is_some();
        let sc = (c.scenarios.iter().find(goals).expect("one with a goal"))
            .id
            .clone();
        let start = |c: &Content| Arc::new(c.with_scenario(&sc).unwrap());
        assert!(earned(&play_out(&start(&c), 3, None)).is_some());
        let with = start(&c.with_packs([&pack]));
        let met = |g: &Game| g.state.seen.keys().any(|id| c.dilemma(id).is_none());
        let game = (1..200)
            .map(|seed| play_out(&with, seed, None))
            .find(met)
            .expect("a pack's dilemma comes up");
        assert!(game.scenario_result().is_some());
        assert_eq!(earned(&game), None);
        let mut p = Profile::default();
        p.add_game(&game, &c);
        assert_eq!(p.career.played, 1);
        assert!(p.dilemmas.keys().all(|id| c.dilemma(id).is_some()));
    }

    #[test]
    fn an_unlock_survives_a_restart() {
        let dir = std::env::temp_dir().join(format!("leader-profile-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let l = ladder();
        assert_eq!(Profile::load_from(&dir), Profile::default());
        let mut p = Profile::default();
        p.finish(&l, "a", Met, "2026-12-02");
        p.save_to(&dir);
        let back = Profile::load_from(&dir);
        assert_eq!(back, p);
        assert!(back.unlocked(&l[1]));

        // A file from a later build with more in it still loads; a broken
        // one is kept aside.
        std::fs::write(dir.join(FILE), r#"{"trophies": ["x"]}"#).unwrap();
        assert_eq!(Profile::load_from(&dir), Profile::default());
        std::fs::write(dir.join(FILE), "{").unwrap();
        assert_eq!(Profile::load_from(&dir), Profile::default());
        assert!(dir.join("profile.json.bad").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// [`play_out`], for tests that need the game to have ended.
    pub(crate) fn finished(content: &Arc<Content>, seed: u64) -> Game {
        let g = play_out(content, seed, None);
        assert!(g.is_over(), "seed {seed} never ended");
        g
    }

    fn shipped() -> Content {
        Content::load_dir(sim::find_content_dir().expect("content dir")).unwrap()
    }

    #[test]
    fn two_games_add_up() {
        let c = Arc::new(shipped());
        let games = [finished(&c, 3), finished(&c, 4)];
        let mut p = Profile::default();
        for g in &games {
            p.add_game(g, &c);
        }
        assert_eq!(p.career.played, 2);
        assert_eq!(p.endings.values().sum::<u32>(), 2);
        for g in &games {
            assert!(
                p.endings
                    .contains_key(&g.state.ending.as_ref().unwrap().cause())
            );
            assert!(g.state.seen.keys().all(|id| p.dilemmas.contains_key(id)));
        }
        let taken: usize = games.iter().map(Game::decisions_taken).sum();
        assert_eq!(p.career.decisions as usize, taken);
        let walked: usize = games.iter().map(|g| g.state.resigned.len()).sum();
        assert_eq!(p.career.resigned.values().sum::<u32>() as usize, walked);
        for (id, met) in &p.dilemmas {
            let d = c.dilemma(id).unwrap();
            assert!((1..=2).contains(&met.games), "{id}");
            for (label, n) in &met.picks {
                assert!(*n <= met.games, "{id}: {label}");
                assert!(d.options.iter().any(|o| &o.label == label), "{id}: {label}");
            }
        }
        assert!(p.dilemmas.values().any(|m| !m.picks.is_empty()));
    }

    #[test]
    fn a_renamed_leader_does_not_split_the_codex() {
        let c = Arc::new(shipped());
        let mut l = c.leader_choices.default_leader();
        l.name = "Ada Quill".into();
        l.party = "The Lantern Party".into();
        let named = Arc::new(c.with_leader(&l));
        let (mut plain, mut own) = (Profile::default(), Profile::default());
        plain.add_game(&finished(&c, 3), &c);
        own.add_game(&finished(&named, 3), &c);
        assert_eq!(plain.dilemmas, own.dilemmas);
    }

    #[test]
    fn going_into_opposition_is_not_a_second_game() {
        let c = Arc::new(shipped());
        let mut g = (0..200)
            .map(|seed| finished(&c, seed))
            .find(|g| g.can_lead_opposition())
            .expect("a loss that leaves enough seats");
        let mut p = Profile::default();
        p.add_game(&g, &c);
        p.keep_run(&g, "2026-12-26");
        let (career, met) = (p.career.clone(), p.dilemmas.clone());
        g.lead_opposition().unwrap();
        g.choose(g.available_options()[0].0).unwrap();
        assert!(g.is_over());
        p.add_game(&g, &c);
        p.keep_run(&g, "2026-12-26");
        assert!(p.runs.len() == 1 && p.runs[0].is(&g));
        assert_eq!(p.career, career);
        assert_eq!(p.endings.get("opposition"), Some(&1));
        assert_eq!(p.dilemmas.len(), met.len() + 1);
        assert!(met.iter().all(|(id, m)| p.dilemmas[id] == *m));
    }

    #[test]
    fn the_last_games_are_kept_to_compare() {
        let c = Arc::new(shipped());
        let mut p = Profile::default();
        let games: Vec<Game> = (1..=RUNS as u64 + 1).map(|s| finished(&c, s)).collect();
        for g in &games {
            p.keep_run(g, "2026-12-26");
        }
        assert_eq!(p.runs.len(), RUNS);
        assert_eq!(p.runs[0].seed, 2, "the oldest goes first");
        let (run, g) = (p.runs.last().unwrap(), games.last().unwrap());
        assert!(run.is(g) && !run.is(&games[0]));
        assert_eq!(run.months, g.month());
        assert_eq!(run.meters.len(), c.meters().count());
        let text = serde_json::to_string(&p).unwrap();
        assert_eq!(serde_json::from_str::<Profile>(&text).unwrap(), p);
    }

    #[test]
    fn renamed_voter_types_keep_their_numbers() {
        let dir = std::env::temp_dir().join(format!("leader-renamed-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let old = r#"{"runs":[{"seed":3,"meters":{"rural":41,"progressives":62,"workers":50}}]}"#;
        std::fs::write(dir.join(FILE), old).unwrap();
        let p = Profile::load_from(&dir);
        let _ = std::fs::remove_dir_all(&dir);
        let want = [("farmers", 41), ("workers", 50), ("young", 62)];
        assert_eq!(p.runs[0].meters, want.map(|(k, v)| (k.into(), v)).into());
        assert!(want.iter().all(|(id, _)| shipped().meter(id).is_some()));
    }

    #[test]
    fn a_daily_challenge_keeps_its_best_score() {
        let c = shipped();
        let start = &c.scenarios[seeds::daily_start(&c)].id;
        let c = Arc::new(c.with_scenario(start).unwrap());
        let date = "2026-12-25".to_string();
        let g = finished(&c, seeds::daily_seed(&date));
        let points = Score::of(&g).unwrap().points();

        let mut p = Profile::default();
        p.finish_daily(&g);
        assert!(p.daily.is_empty(), "never started as a challenge");
        p.daily.insert(date.clone(), None);
        p.finish_daily(&g);
        assert_eq!(p.daily[&date], Some(points));
        p.daily.insert(date.clone(), Some(points + 1));
        p.finish_daily(&g);
        assert_eq!(p.daily[&date], Some(points + 1));
        let text = serde_json::to_string(&p).unwrap();
        assert_eq!(serde_json::from_str::<Profile>(&text).unwrap(), p);
    }

    #[test]
    fn ties_for_most_resigned_go_by_name() {
        let mut c = Career::default();
        assert_eq!((c.most_resigned(), c.average_lean()), (None, None));
        for (name, n) in [("Bo", 2), ("Al", 2), ("Cy", 1)] {
            c.resigned.insert(name.into(), n);
        }
        assert_eq!(c.most_resigned(), Some(("Al", 2)));
    }

    #[test]
    fn a_career_is_linked_to_the_one_it_followed() {
        let dir = sim::find_content_dir().expect("content");
        let c = Arc::new(Content::load_dir(dir).expect("loads"));
        let mut p = Profile::default();
        let first = play_out(&c, 1, None);
        p.keep_run(&first, "2026-12-27");
        p.keep_run(&play_out(&c, 2, None), "2026-12-27");
        p.keep_run(&play_out(&c, 3, Inheritance::of(&first)), "2026-12-27");
        // The link survives the file.
        let text = serde_json::to_string(&p).unwrap();
        let mut p: Profile = serde_json::from_str(&text).unwrap();
        assert_eq!([0, 1, 2].map(|n| p.followed(n)), [None, None, Some(0)]);
        // And outlives the game it points to only as words.
        p.runs.remove(0);
        assert_eq!(p.followed(1), None);
        assert!(p.runs[1].began.is_some());
    }

    #[test]
    fn memoirs_are_kept_with_the_game_and_handed_on() {
        let dir = sim::find_content_dir().expect("content");
        let c = Arc::new(Content::load_dir(dir).expect("loads"));
        let mut p = Profile::default();
        let first = (1..60)
            .map(|seed| play_out(&c, seed, None))
            .find(|g| g.can_lead_opposition() && !sim::own_memoir::chapters(g).is_empty());
        let mut first = first.expect("a lost election to write about");
        let book = publish(&first, &crate::screens::sample_memoir(&first)).unwrap();
        assert!(!p.shelve(&first, book.clone()), "not kept yet");
        p.keep_run(&first, "2026-12-30");
        assert!(p.shelve(&first, book.clone()));
        let text = serde_json::to_string(&p).unwrap();
        let mut p: Profile = serde_json::from_str(&text).unwrap();
        assert_eq!(p.run_of(&first).unwrap().memoir, Some(book.clone()));

        // The next leader finds it, and the careers are still linked.
        let left = p.runs[0].left.clone();
        let next = play_out(&c, 3, left);
        let said = next.handover_memoirs().expect("a book on the shelf");
        assert!(said.contains(&book.title) && said.contains(&book.line));
        assert!(!said.contains(['{', '}']), "{said}");
        p.keep_run(&next, "2026-12-30");
        assert_eq!(p.followed(1), Some(0));

        // Going on into opposition doesn't take it off the shelf.
        first.lead_opposition().unwrap();
        first.choose(first.available_options()[0].0).unwrap();
        p.keep_run(&first, "2026-12-30");
        assert!(p.runs[0].left.as_ref().unwrap().memoir.is_some());
    }

    #[test]
    fn a_game_kept_before_inheritances_still_loads() {
        let p: Profile = serde_json::from_str(r#"{"runs": [{"seed": 5}]}"#).unwrap();
        assert_eq!(p.runs[0].left, None);
        assert_eq!(p.runs[0].memoir, None);
        assert_eq!(p.followed(0), None);
    }
}
