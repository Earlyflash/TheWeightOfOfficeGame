//! Monte-Carlo balance testing: play thousands of games with simple bot
//! policies and report how the content behaves. This is the second gate for
//! automated changes — it catches "solved" dilemmas, dead content and
//! difficulty drift that a static validator can't see.

use crate::capital::Spend;
use crate::content::{Choice, Content, Dilemma, Effects, MeterRef};
use crate::crisis::CrisisOutcome;
use crate::election::shortfall;
use crate::game::{Ending, Game};
use crate::inheritance::Inheritance;
use crate::inquiry::{Finding, Given, Inquiry, Proof, Reply, Topic};
use crate::projects::{ProjectDef, ProjectMove, ProjectOutcome};
use crate::questions::Tone;
use crate::rng::Rng;
use crate::scenario::ScenarioResult;
use crate::unlocks::{self, Unlocks};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Policy {
    /// Uniformly random choices: a floor. Should mostly lose.
    Random,
    /// One-step lookahead maximising a survival + popularity heuristic:
    /// a stand-in for a competent player. Should win a fair share.
    Greedy,
    /// Only cares about the vote; ignores the treasury etc.
    Populist,
}

impl std::str::FromStr for Policy {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "random" => Ok(Policy::Random),
            "greedy" => Ok(Policy::Greedy),
            "populist" => Ok(Policy::Populist),
            _ => Err(format!("unknown policy '{s}' (random|greedy|populist)")),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct DilemmaStats {
    pub fired: u64,
    /// Fraction of times each option was picked (by index).
    pub pick_share: Vec<f64>,
    /// Times the dilemma was put off ("Sleep on it") instead of decided.
    pub deferred: u64,
    /// Times a minister decided it, on an evening the bot took another
    /// paper (see [`crate::evenings`]). Left out when that never happened.
    #[serde(skip_serializing_if = "none")]
    pub delegated: u64,
}

fn none(n: &u64) -> bool {
    *n == 0
}

/// How much one type or region of voters had to do with the lost elections.
#[derive(Debug, Clone, Default, Serialize)]
pub struct LossCause {
    /// Lost elections where it cost more votes than any other.
    pub worst: u64,
    /// Mean vote share (points) it cost over the lost elections, against
    /// approval of 50. Below zero = it did better than that.
    pub points: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct BalanceReport {
    pub policy: Policy,
    pub runs: u64,
    pub win_rate: f64,
    /// Share of games that met the scenario's goal (gold included), and
    /// that met it at gold. Only for scenarios with a goal.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub goal_met_rate: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gold_rate: Option<f64>,
    pub mean_turns: f64,
    /// Mean papers decided per game, a crisis's extra ones included.
    pub mean_decisions: f64,
    /// Mean "Sleep on it" deferrals per game.
    pub mean_defers: f64,
    /// Mean decisions per game softened with political capital.
    pub mean_spends: f64,
    /// Mean decisions per game left to a minister, on evenings with more
    /// than one paper. Only while those are switched on.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mean_delegated: Option<f64>,
    pub endings: BTreeMap<String, u64>,
    /// How each long crisis went (see [`crate::crisis`]), by its id: games
    /// in which it was `won`, `lost`, `backed_out`, or still `running` when
    /// the game ended.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub crises: BTreeMap<String, BTreeMap<String, u64>>,
    /// How each great project went (see [`crate::projects`]), by its id:
    /// games in which it was `finished`, `cancelled`, or left `unfinished`.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub projects: BTreeMap<String, BTreeMap<String, u64>>,
    /// How the history books judged the leader's private aim (see
    /// [`crate::background`]), by the id of the fragment they told. Only for
    /// leaders with a background.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub aims: BTreeMap<String, u64>,
    /// Who the elections that ended a game were lost with, by voter type and
    /// by region. Empty when none was.
    pub lost_by_type: BTreeMap<String, LossCause>,
    pub lost_by_region: BTreeMap<String, LossCause>,
    pub mean_final: BTreeMap<String, f64>,
    pub dilemmas: BTreeMap<String, DilemmaStats>,
    /// Non-followup dilemmas that never fired across all runs. Those only an
    /// inherited country can have count only in one.
    pub never_fired: Vec<String>,
    /// (dilemma, option index, share) where one option dominates. An index
    /// equal to the dilemma's option count means "Sleep on it": the bot
    /// puts it off nearly every time it lands.
    pub dominant_options: Vec<(String, usize, f64)>,
}

pub const DOMINANT_THRESHOLD: f64 = 0.97;

/// With everything unlocked. See [`run_with`].
pub fn run(content: Arc<Content>, policy: Policy, runs: u64, seed: u64) -> BalanceReport {
    run_with(content, policy, runs, seed, None)
}

/// Play `runs` games with `policy` and only the extra content `unlocks`
/// opens (`None` = all of it).
pub fn run_with(
    content: Arc<Content>,
    policy: Policy,
    runs: u64,
    seed: u64,
    unlocks: Option<Unlocks>,
) -> BalanceReport {
    run_after(content, policy, runs, seed, unlocks, &[])
}

/// [`run_with`] once for every background the player can pick, by id, side
/// by side. Each plays the same seeds, so they differ only by who you were.
pub fn run_backgrounds(
    content: &Content,
    policy: Policy,
    runs: u64,
    seed: u64,
    unlocks: Option<&Unlocks>,
) -> Vec<(String, BalanceReport)> {
    let backgrounds = &content.leader_choices.background;
    std::thread::scope(|s| {
        let jobs: Vec<_> = backgrounds
            .iter()
            .filter_map(|b| Some((b.id.clone(), Arc::new(content.with_background(&b.id)?))))
            .map(|(id, c)| {
                let unlocks = unlocks.cloned();
                (
                    id,
                    s.spawn(move || run_with(c, policy, runs, seed, unlocks)),
                )
            })
            .collect();
        jobs.into_iter()
            .map(|(id, job)| (id, job.join().expect("a balance run panicked")))
            .collect()
    })
}

/// [`run_with`], with game `i` started from inheritance `i` of `left` (and
/// round again); none = normal new games.
fn run_after(
    content: Arc<Content>,
    policy: Policy,
    runs: u64,
    seed: u64,
    unlocks: Option<Unlocks>,
    left: &[Inheritance],
) -> BalanceReport {
    let mut wins = 0u64;
    let (mut met, mut gold) = (0u64, 0u64);
    let mut turns = 0u64;
    let mut endings: BTreeMap<String, u64> = BTreeMap::new();
    let mut lost_by_type = BTreeMap::new();
    let mut lost_by_region = BTreeMap::new();
    let mut lost = 0u64;
    let mut final_sum: BTreeMap<String, f64> = BTreeMap::new();
    let mut tally = Tally::new(&content);
    let mut delegated: BTreeMap<String, u64> = BTreeMap::new();
    let mut decisions = 0u64;
    let mut crises: BTreeMap<String, BTreeMap<String, u64>> = BTreeMap::new();
    let mut projects: BTreeMap<String, BTreeMap<String, u64>> = BTreeMap::new();
    let mut aims: BTreeMap<String, u64> = BTreeMap::new();

    let mut seeder = Rng::new(seed);
    let content = match left.first() {
        // Once for all of them: the bots' last leaders have no names.
        some @ Some(_) => Content::for_inheritance(content, some),
        None => content,
    };
    for i in 0..runs {
        let after = (!left.is_empty()).then(|| left[i as usize % left.len()].clone());
        let (seed, unlocks) = (seeder.next_u64(), unlocks.clone());
        let mut game = Game::start(Arc::clone(&content), seed, unlocks, after);
        let mut bot = Rng::new(seeder.next_u64());
        play(&mut game, policy, &mut bot, &mut tally);
        turns += game.state.turn as u64;
        decisions += game.state.history.len() as u64;
        for f in crate::legacy::fragments(&game) {
            if f.id.starts_with(crate::background::AIM_PREFIX) {
                *aims.entry(f.id.clone()).or_default() += 1;
            }
        }
        for run in &game.state.crises {
            let how = run.outcome.map_or("running", CrisisOutcome::name);
            let went = crises.entry(run.id.clone()).or_default();
            *went.entry(how.to_string()).or_default() += 1;
        }
        if let Some(run) = &game.state.project {
            let how = run.outcome.map_or("unfinished", ProjectOutcome::name);
            let went = projects.entry(run.id.clone()).or_default();
            *went.entry(how.to_string()).or_default() += 1;
        }
        for o in game.state.history.iter().filter(|o| o.by.is_some()) {
            *delegated.entry(o.dilemma.clone()).or_default() += 1;
        }
        match game.scenario_result() {
            Some(ScenarioResult::Gold) => {
                met += 1;
                gold += 1;
            }
            Some(ScenarioResult::Met) => met += 1,
            _ => {}
        }
        match &game.state.ending {
            Some(e) => {
                if e.is_win() {
                    wins += 1;
                }
                *endings.entry(e.cause()).or_default() += 1;
            }
            None => *endings.entry("stalled".into()).or_default() += 1,
        }
        if let (Some(Ending::LostElection { .. }), Some(el)) =
            (&game.state.ending, game.state.elections.last())
        {
            lost += 1;
            let by_type = shortfall(&content, &el.groups, |g| Some(&g.faction));
            let by_region = shortfall(&content, &el.groups, |g| g.region.as_deref());
            blame(&mut lost_by_type, by_type);
            blame(&mut lost_by_region, by_region);
        }
        for (k, v) in &game.meter_values() {
            *final_sum.entry(k.clone()).or_default() += *v as f64;
        }
    }

    let n = runs.max(1) as f64;
    let inherits = !left.is_empty();
    for cause in lost_by_type.values_mut().chain(lost_by_region.values_mut()) {
        cause.points /= lost.max(1) as f64;
    }
    let mut dilemmas = BTreeMap::new();
    let mut never_fired = Vec::new();
    // Switched off, the great projects leave their dilemmas out of reach.
    let project_flags = if content.projects().is_empty() {
        crate::projects::flags(&content).collect()
    } else {
        BTreeSet::new()
    };
    let mut dominant_options = Vec::new();
    for d in &content.dilemmas {
        let counts = &tally.picks[&d.id];
        let fired: u64 = counts.iter().sum();
        let deferred = tally.defers.get(&d.id).copied().unwrap_or(0);
        let left = delegated.get(&d.id).copied().unwrap_or(0);
        let pick_share: Vec<f64> = counts
            .iter()
            .map(|c| {
                if fired == 0 {
                    0.0
                } else {
                    *c as f64 / fired as f64
                }
            })
            .collect();
        let open = unlocks::is_open(unlocks.as_ref(), &d.unlock);
        let possible = open
            && !crate::subjects::skips(&content.skipped, &d.subjects)
            && (inherits || !d.requires.needs_inheritance())
            && (project_flags.is_empty() || !d.requires.needs_project(&project_flags));
        if fired + left == 0 && !d.followup_only && possible {
            never_fired.push(d.id.clone());
        }
        if fired >= 20
            && policy != Policy::Random
            && let Some((i, s)) = pick_share
                .iter()
                .enumerate()
                .max_by(|a, b| a.1.total_cmp(b.1))
            && *s >= DOMINANT_THRESHOLD
        {
            dominant_options.push((d.id.clone(), i, *s));
        }
        let defer_share = deferred as f64 / (fired + deferred).max(1) as f64;
        if deferred >= 20 && defer_share >= DOMINANT_THRESHOLD {
            dominant_options.push((d.id.clone(), d.options.len(), defer_share));
        }
        dilemmas.insert(
            d.id.clone(),
            DilemmaStats {
                fired,
                pick_share,
                deferred,
                delegated: left,
            },
        );
    }

    BalanceReport {
        policy,
        runs,
        win_rate: wins as f64 / n,
        goal_met_rate: content.goal().map(|_| met as f64 / n),
        gold_rate: content
            .goal()
            .and_then(|g| g.gold.as_ref())
            .map(|_| gold as f64 / n),
        mean_turns: turns as f64 / n,
        mean_decisions: decisions as f64 / n,
        mean_spends: tally.spends as f64 / n,
        mean_delegated: content
            .world
            .evenings
            .enabled
            .then(|| delegated.values().sum::<u64>() as f64 / n),
        mean_defers: tally.defers.values().sum::<u64>() as f64 / n,
        endings,
        crises,
        projects,
        aims,
        lost_by_type,
        lost_by_region,
        mean_final: final_sum.into_iter().map(|(k, v)| (k, v / n)).collect(),
        dilemmas,
        never_fired,
        dominant_options,
    }
}

/// How `policy` does in the country another career left behind (see
/// [`crate::inheritance`]), by what sort of career that was.
#[derive(Debug, Clone, Serialize)]
pub struct ChainReport {
    /// The third of first careers that left the least behind.
    pub bad: BalanceReport,
    pub average: BalanceReport,
    /// The third that left the most.
    pub good: BalanceReport,
    /// The twentieth that left the very least.
    pub worst: BalanceReport,
    /// The twentieth that left the very most.
    pub best: BalanceReport,
}

/// Play `runs` first careers, half with `policy` and half at random so that
/// they end in every kind of state, then a third as many second careers
/// after each kind. `None` where nothing can be inherited: in a scenario, or
/// without an `[inheritance]`.
pub fn run_chain(
    content: Arc<Content>,
    policy: Policy,
    runs: u64,
    seed: u64,
    unlocks: Option<Unlocks>,
) -> Option<ChainReport> {
    if content.scenario.is_some() {
        return None;
    }
    let cfg = content.world.inheritance.as_ref()?;
    let mut seeder = Rng::new(seed);
    let mut tally = Tally::new(&content);
    let mut left: Vec<Inheritance> = (0..runs.max(3))
        .filter_map(|i| {
            let first = [policy, Policy::Random][i as usize % 2];
            let seed = seeder.next_u64();
            let mut game = Game::with_unlocks(Arc::clone(&content), seed, unlocks.clone());
            let mut bot = Rng::new(seeder.next_u64());
            play(&mut game, first, &mut bot, &mut tally);
            Inheritance::of(&game)
        })
        .collect();
    // Every meter is better high than low, so their sum ranks the starts.
    left.sort_by_key(|i| i.start_values(cfg, &content).values().sum::<i32>());
    let third = left.len().div_ceil(3);
    let tail = left.len().div_ceil(20);
    let next = seeder.next_u64();
    let after = |left: &[Inheritance]| {
        let runs = third as u64;
        run_after(
            Arc::clone(&content),
            policy,
            runs,
            next,
            unlocks.clone(),
            left,
        )
    };
    Some(ChainReport {
        bad: after(&left[..third]),
        average: after(&left[third..left.len() - third]),
        good: after(&left[left.len() - third..]),
        worst: after(&left[..tail]),
        best: after(&left[left.len() - tail..]),
    })
}

/// What the bots did over a batch of games.
struct Tally {
    /// dilemma id -> times each option was picked.
    picks: BTreeMap<String, Vec<u64>>,
    /// dilemma id -> times it was put off.
    defers: BTreeMap<String, u64>,
    /// Decisions softened with political capital.
    spends: u64,
}

impl Tally {
    fn new(content: &Content) -> Self {
        let blank = |d: &Dilemma| (d.id.clone(), vec![0; d.options.len()]);
        Self {
            picks: content.dilemmas.iter().map(blank).collect(),
            defers: BTreeMap::new(),
            spends: 0,
        }
    }
}

/// Play `game` to its end with `policy`.
fn play(game: &mut Game, policy: Policy, bot: &mut Rng, tally: &mut Tally) {
    let guard = game.content.total_turns() as usize * 4 + 16;
    for _ in 0..guard {
        if game.is_over() {
            break;
        }
        // A hung parliament: govern the way the sim used to choose.
        if game.forming_government().is_some() {
            if game.form_government(game.default_government()).is_err() {
                break;
            }
            continue;
        }
        take_paper(game, policy, bot);
        answer_questions(game, policy, bot);
        face_inquiry(game, policy, bot);
        let Some(d) = game.current_dilemma() else {
            break;
        };
        let id = d.id.clone();
        maybe_reshuffle(game, policy, bot);
        set_budget(game, policy, bot);
        run_project(game, policy, bot);
        let opts = game.available_options();
        let pick = match policy {
            Policy::Random => opts[bot.below(opts.len() as u64) as usize].0,
            Policy::Greedy | Policy::Populist => best_option(game, &opts, policy, bot),
        };
        // A careful bot sleeps on a decision when every option is bad
        // enough that paying to wait, and facing worse losses later,
        // still looks better. The random floor never does.
        if policy != Policy::Random && should_defer(game, &opts, pick, policy) {
            *tally.defers.entry(id).or_default() += 1;
            if game.defer().is_err() {
                break;
            }
            continue;
        }
        if let Some(v) = tally.picks.get_mut(&id) {
            v[pick] += 1;
        }
        take_sides(game, policy, bot);
        let spend = worth_spending(game, pick, policy);
        tally.spends += u64::from(spend.is_some());
        if game.choose_spending(pick, spend).is_err() {
            break;
        }
    }
}

/// Add one lost election's `cost` (points by type or region) to the causes.
/// Points are summed here; [`run_with`] divides them at the end.
fn blame(causes: &mut BTreeMap<String, LossCause>, cost: BTreeMap<&str, f32>) {
    let mut worst: Option<(&str, f32)> = None;
    for (id, pts) in cost {
        causes.entry(id.to_string()).or_default().points += f64::from(pts);
        if worst.is_none_or(|(_, w)| pts > w) {
            worst = Some((id, pts));
        }
    }
    if let Some((id, _)) = worst {
        causes.entry(id.to_string()).or_default().worst += 1;
    }
}

/// Reshuffle night. A careful bot sacks the shakiest minister (turned
/// disloyal, or close to resigning) so a walkout doesn't count towards
/// collapse. The random floor sometimes sacks someone for no reason.
fn maybe_reshuffle(game: &mut Game, policy: Policy, rng: &mut Rng) {
    if game.reshuffles_left() == 0 {
        return;
    }
    let ids: Vec<String> = game
        .content
        .world
        .advisors
        .iter()
        .map(|a| a.id.clone())
        .filter(|id| game.can_reshuffle(id).is_ok())
        .collect();
    if ids.is_empty() {
        return;
    }
    let pick = match policy {
        Policy::Random => {
            if rng.below(12) != 0 {
                return;
            }
            ids[rng.below(ids.len() as u64) as usize].clone()
        }
        Policy::Greedy | Policy::Populist => {
            let shaky = game.content.world.cabinet.resign_below + 10;
            let Some(id) = ids
                .iter()
                .filter(|id| {
                    game.state.flags.contains(&format!("disloyal_{id}"))
                        && game.confidence(id) <= shaky
                })
                .min_by_key(|id| game.confidence(id))
            else {
                return;
            };
            id.clone()
        }
    };
    // Can't fail: `pick` passed can_reshuffle above.
    let _ = game.reshuffle(&pick);
}

/// Question time. A careful bot sees the true figures: it hits back at an
/// unfair question and owns up to a fair one, unless that would leave the
/// minister close to resigning. The random floor picks any tone.
fn answer_questions(game: &mut Game, policy: Policy, rng: &mut Rng) {
    let shaky = game.content.world.cabinet.resign_below + 15;
    while let Some(q) = game.question() {
        let tone = if policy == Policy::Random {
            Tone::ALL[rng.below(3) as usize]
        } else if !game.meets(&q.def.fair) {
            Tone::Attack
        } else if game.confidence(&q.def.minister) > shaky {
            Tone::Concede
        } else {
            Tone::Deflect
        };
        // Can't fail: there is a question.
        let _ = game.answer(tone);
    }
}

/// Under oath. A careful bot gives the answer with the best expected result,
/// knowing what its Justice Minister thinks the inquiry has but not what it
/// holds. The random floor picks any answer.
fn face_inquiry(game: &mut Game, policy: Policy, rng: &mut Rng) {
    while game.hearing().is_some() {
        let reply = if policy == Policy::Random {
            Reply::ALL[rng.below(3) as usize]
        } else {
            best_reply(game, policy)
        };
        // Can't fail: there is a question.
        let _ = game.testify(reply);
    }
}

fn best_reply(game: &Game, policy: Policy) -> Reply {
    let Some(run) = &game.state.inquiry else {
        return Reply::Truth;
    };
    let cfg = &game.content.world.inquiry;
    let thinks = run.counsel.as_ref().map(|(_, p)| *p);
    let value = |fx: &Effects| score_effects(game, fx, policy, &mut game.meter_values());
    let oath = Oath {
        cfg,
        thinks,
        replies: Reply::ALL.map(|r| value(&cfg.reply(r).effects)),
        proved: value(&cfg.proved.effects),
        findings: Finding::ALL.map(|f| value(&cfg.finding(f).effects)),
    };
    let mut best = (f64::NEG_INFINITY, Reply::Truth);
    for r in Reply::ALL {
        let v = oath.expect(&run.given, r);
        if v > best.0 {
            best = (v, r);
        }
    }
    best.1
}

/// What the answers to an inquiry are worth to a careful bot.
struct Oath<'a> {
    cfg: &'a Inquiry,
    /// What its Justice Minister says the inquiry has (`Some(None)` =
    /// nothing), if there is one.
    thinks: Option<Option<Proof>>,
    /// Each reply's own effects, in [`Reply::ALL`] order, those of a
    /// half-truth proved wrong, and each finding's.
    replies: [f64; 3],
    proved: f64,
    findings: [f64; 3],
}

impl Oath<'_> {
    /// How likely a half-truth on `topic` is to be proved wrong, as far as
    /// the bot can tell: it takes the minister at their word about what
    /// there is, and allows for the chance that there is more, or that they
    /// only say there is nothing.
    fn risk(&self, topic: Topic) -> f64 {
        let chance = self.cfg.chance as f64;
        match self.thinks {
            Some(Some(Proof::Record)) => 0.5 + 0.5 * chance,
            Some(Some(p)) if p.covers(topic) => 1.0,
            Some(None) => chance / 4.0,
            _ => chance,
        }
    }

    /// The best that can be expected from answering `reply` after `given`,
    /// and as well as possible from then on.
    fn expect(&self, given: &[Given], reply: Reply) -> f64 {
        let topic = Topic::ALL[given.len()];
        let after = |proved| {
            let mut all = given.to_vec();
            all.push(Given {
                topic,
                reply,
                proved,
            });
            if all.len() == Topic::ALL.len() {
                return self.findings[Finding::of(&all) as usize];
            }
            let next = Reply::ALL.map(|r| self.expect(&all, r));
            next.into_iter().fold(f64::NEG_INFINITY, f64::max)
        };
        let times = given.iter().filter(|g| g.reply == reply).count() as f64 + 1.0;
        let own = self.replies[reply as usize];
        match reply {
            Reply::Truth => own + after(None),
            Reply::DontRecall => own * times + after(None),
            Reply::HalfTruth => {
                let p = self.risk(topic);
                p * (self.proved + after(Some(Proof::Record))) + (1.0 - p) * (own + after(None))
            }
        }
    }
}

/// The yearly budget, while the policies are switched on. A careful bot
/// moves each policy it may still change this year to the level whose next
/// year looks best from here. The random floor sometimes moves one for no
/// reason.
fn set_budget(game: &mut Game, policy: Policy, rng: &mut Rng) {
    let defs: Vec<(String, usize)> = game
        .content
        .policies()
        .iter()
        .map(|p| (p.id.clone(), p.levels.len()))
        .collect();
    if defs.is_empty() {
        return;
    }
    if policy == Policy::Random {
        if rng.below(4) == 0 {
            let (id, levels) = &defs[rng.below(defs.len() as u64) as usize];
            // Refused if it has changed this year or is there already.
            let _ = game.set_policy(id, rng.below(*levels as u64) as usize);
        }
        return;
    }
    let year = 12_u32.div_ceil(game.content.world.game.months_per_turn.max(1));
    for (id, levels) in defs {
        let Some(now) = game.policy_level(&id) else {
            continue;
        };
        let value = |level: usize| {
            let mut projected = game.meter_values();
            let drift = game.policy_drift(year, &[(id.as_str(), level)]);
            score_effects(game, &drift, policy, &mut projected) - danger(game, &projected)
        };
        let mut best = (value(now), now);
        for level in 0..levels {
            let v = value(level);
            if v > best.0 && game.can_set_policy(&id, level).is_ok() {
                best = (v, level);
            }
        }
        if best.1 != now {
            // Can't fail: `can_set_policy` just passed.
            let _ = game.set_policy(&id, best.1);
        }
    }
}

/// What finishing `def` from `built` stages on is worth to a careful bot,
/// over what the years of work still cost.
fn project_value(game: &Game, def: &ProjectDef, built: usize, policy: Policy) -> f64 {
    let mut projected = game.meter_values();
    let mut s = 0.0;
    for stage in def.stage.iter().skip(built) {
        s += score_effects(game, &def.cost, policy, &mut projected);
        s += score_effects(game, &stage.effects, policy, &mut projected);
    }
    s
}

/// What losing this year's work on the project costs a careful bot, at least:
/// the harm of starving it, and its share of what the rest is worth.
fn year_of_work(game: &Game, policy: Policy) -> f64 {
    let Some((def, run)) = game.project() else {
        return 0.0;
    };
    let left = def.stage.len().saturating_sub(run.built).max(1) as f64;
    let share = project_value(game, def, run.built, policy).max(0.0) / left;
    share - score_effects(game, &def.starved.effects, policy, &mut game.meter_values())
}

/// The great project, if any are on offer. A careful bot starts the one
/// worth most to it once they are laid before it, pauses it in a year whose bill would leave a meter
/// near its fail line, and protects a raided year when it can spare the
/// capital. The random floor does things for no reason.
fn run_project(game: &mut Game, policy: Policy, rng: &mut Rng) {
    if game.content.projects().is_empty() {
        return;
    }
    let mut moves: Vec<ProjectMove> = game
        .content
        .projects()
        .iter()
        .map(|p| ProjectMove::Start {
            project: p.id.clone(),
        })
        .collect();
    if policy == Policy::Random {
        moves.extend([
            ProjectMove::Pause,
            ProjectMove::Resume,
            ProjectMove::Cancel,
            ProjectMove::Protect,
        ]);
        if rng.below(6) == 0 {
            let mv = moves.swap_remove(rng.below(moves.len() as u64) as usize);
            // Refused if it makes no sense now.
            let _ = game.move_project(mv);
        }
        return;
    }
    let pick = match game.project() {
        None if !game.project_due() => None,
        None => {
            let mut best = (0.0, None);
            for (def, mv) in game.content.projects().iter().zip(moves) {
                let v = project_value(game, def, 0, policy);
                if v > best.0 {
                    best = (v, Some(mv));
                }
            }
            best.1
        }
        Some((def, run)) => {
            let now = game.meter_values();
            let mut billed = now.clone();
            score_effects(game, &def.cost, policy, &mut billed);
            let risk = danger(game, &billed) - danger(game, &now);
            let tight = risk > year_of_work(game, policy);
            if run.paused {
                (!tight).then_some(ProjectMove::Resume)
            } else if run.raided {
                let price = def.protect_cost as f64 * CAPITAL_POINT;
                (price < year_of_work(game, policy)).then_some(ProjectMove::Protect)
            } else {
                tight.then_some(ProjectMove::Pause)
            }
        }
    };
    if let Some(mv) = pick {
        // Refused if it is too late, or changed this year already.
        let _ = game.move_project(mv);
    }
}

/// Conflicting accounts: a careful bot backs the minister whose accounts
/// have held up better so far, if either has. The random floor backs one of
/// them, or neither, by chance.
fn take_sides(game: &mut Game, policy: Policy, rng: &mut Rng) {
    let who: Vec<String> = game.accounts().iter().map(|a| a.advisor.clone()).collect();
    let [a, b] = who.as_slice() else {
        return;
    };
    let pick = if policy == Policy::Random {
        who.get(rng.below(3) as usize)
    } else {
        let score = |id: &str| {
            let (right, all) = game.track_record(id);
            2 * right as i32 - all as i32
        };
        match score(a).cmp(&score(b)) {
            std::cmp::Ordering::Greater => Some(a),
            std::cmp::Ordering::Less => Some(b),
            std::cmp::Ordering::Equal => None,
        }
    };
    // Can't fail: both just gave their accounts.
    let _ = game.back(pick.map(String::as_str));
}

/// An evening with more than one paper: a careful bot takes the one where
/// leaving it to the minister would cost most against its own pick. The
/// random floor takes any.
fn take_paper(game: &mut Game, policy: Policy, rng: &mut Rng) {
    let ids: Vec<String> = game.papers().iter().map(|d| d.id.clone()).collect();
    if ids.len() < 2 {
        return;
    }
    let pick = if policy == Policy::Random {
        rng.below(ids.len() as u64) as usize
    } else {
        let mut best = (0, f64::NEG_INFINITY);
        for (n, id) in ids.iter().enumerate() {
            // Can't fail: it is on the desk, and nothing has been put to a vote.
            let _ = game.open_paper(id);
            let cost = cost_of_leaving(game, policy);
            if cost > best.1 {
                best = (n, cost);
            }
        }
        best.0
    };
    let _ = game.open_paper(&ids[pick]);
}

/// How much worse the minister's pick on the open paper looks than the best
/// option, on the scale of [`score`].
fn cost_of_leaving(game: &Game, policy: Policy) -> f64 {
    let theirs = game
        .current_dilemma()
        .and_then(|d| game.decides(d))
        .and_then(|seat| game.deputy_pick(seat));
    let (mut best, mut left) = (f64::NEG_INFINITY, f64::NEG_INFINITY);
    for (i, c) in game.available_options() {
        let v = option_value(game, i, c, policy);
        best = best.max(v);
        if theirs == Some(i) {
            left = v;
        }
    }
    best - left
}

/// What taking option `i` of the pending dilemma looks worth.
fn option_value(game: &Game, i: usize, c: &Choice, policy: Policy) -> f64 {
    score(game, c, &game.option_effects(c), policy)
        + cabinet_score(game, i, policy, None)
        + c.capital
            .as_ref()
            .map_or(0.0, |g| g.gain as f64 * CAPITAL_POINT)
        - if c.raids_project {
            year_of_work(game, policy)
        } else {
            0.0
        }
}

fn best_option(game: &Game, opts: &[(usize, &Choice)], policy: Policy, rng: &mut Rng) -> usize {
    let mut best = (f64::NEG_INFINITY, opts[0].0);
    for (i, c) in opts {
        // Tiny jitter breaks ties without biasing to option 0.
        let s = option_value(game, *i, c, policy) + rng.unit() * 0.01;
        if s > best.0 {
            best = (s, *i);
        }
    }
    best.1
}

/// Whether putting the dilemma off beats taking `pick` now. Deferring
/// pays `defer.cost` now, and the best option later with its losses
/// escalated, discounted a little because the moment may be better then.
fn should_defer(game: &Game, opts: &[(usize, &Choice)], pick: usize, policy: Policy) -> bool {
    if !game.can_defer() {
        return false;
    }
    let Some(d) = game.current_dilemma() else {
        return false;
    };
    let cfg = &game.content.world.defer;
    let factor = d
        .deferred
        .as_ref()
        .and_then(|x| x.escalate)
        .unwrap_or(cfg.escalate)
        .max(1.0);
    let Some(&(_, chosen)) = opts.iter().find(|(i, _)| *i == pick) else {
        return false;
    };
    let now =
        score(game, chosen, &chosen.at_once(), policy) + cabinet_score(game, pick, policy, None);
    let later = opts
        .iter()
        .map(|(i, c)| {
            score(game, c, &Game::escalate(&c.at_once(), factor), policy)
                + cabinet_score(game, *i, policy, None)
        })
        .fold(f64::NEG_INFINITY, f64::max);
    let cost = score_effects(game, &cfg.cost, policy, &mut game.meter_values());
    cost + 0.85 * later > now
}

/// What a point of political capital is worth to a careful bot, on the
/// scale of [`score`]: high, so that it spends only on the hard calls.
const CAPITAL_POINT: f64 = 3.0;

/// What a careful bot spends political capital on when it takes `option`:
/// whichever use saves most over keeping the capital for a worse day, if
/// any does. With the purse nearly full there is less to
/// save it for. The random floor never spends.
fn worth_spending(game: &Game, option: usize, policy: Policy) -> Option<Spend> {
    if policy == Policy::Random {
        return None;
    }
    let c = game.current_dilemma()?.options.get(option)?;
    let value = |spend| {
        score(game, c, &game.option_effects_with(c, spend), policy)
            + cabinet_score(game, option, policy, spend)
    };
    let full = game.capital() + 2 >= game.content.world.capital.max;
    let bar = if full {
        CAPITAL_POINT / 2.0
    } else {
        CAPITAL_POINT
    };
    let plain = value(None);
    let mut best: Option<(Spend, f64)> = None;
    for spend in Spend::ALL {
        if !game.can_spend(option, spend) {
            continue;
        }
        let price = bar * game.capital_cost(spend) as f64;
        let net = value(Some(spend)) - plain - price;
        if net >= 0.0 && best.is_none_or(|(_, n)| net > n) {
            best = Some((spend, net));
        }
    }
    best.map(|(s, _)| s)
}

/// Keeping ministers on side: small value per point, steep penalty for
/// pushing someone toward resignation (worse the closer to collapse).
fn cabinet_score(game: &Game, option: usize, policy: Policy, spend: Option<Spend>) -> f64 {
    let Some(d) = game.current_dilemma() else {
        return 0.0;
    };
    let cfg = &game.content.world.cabinet;
    let weight = if policy == Policy::Populist { 0.1 } else { 0.4 };
    let pressure = 1.0 + game.state.resigned.len() as f64;
    let mut s = 0.0;
    for (adv, delta) in game.cabinet_deltas_with(d, option, spend) {
        s += delta as f64 * weight;
        let after = game.confidence(&adv) + delta;
        let gap = (after - cfg.resign_below) as f64;
        if gap < 15.0 {
            s -= (15.0 - gap.max(0.0)).powi(2) * 0.3 * pressure;
        }
    }
    s
}

/// Weighted value of meter changes, applied to `projected` as it goes.
fn score_effects(
    game: &Game,
    effects: &Effects,
    policy: Policy,
    projected: &mut BTreeMap<String, i32>,
) -> f64 {
    let content = &game.content;
    let total_w: f32 = content.world.factions.iter().map(|f| f.weight).sum();
    let mut s = 0.0;
    // A trait counts as the approval it wins or loses, like any effect.
    for (k, d) in content.landed(effects) {
        let Some(def) = content.meter(k) else {
            continue;
        };
        let w = match content.meter_ref(k) {
            Some(MeterRef::Faction(_)) => {
                let share = (def.weight / total_w.max(1e-6)) as f64;
                share * 6.0
            }
            _ if policy == Policy::Populist => 0.1,
            _ => 1.0,
        };
        // Scarcity: a point matters more when the meter is low.
        let cur = projected.get(k).copied().unwrap_or(def.start);
        let span = (def.max - def.min).max(1) as f64;
        let frac = (cur - def.min) as f64 / span;
        let scarcity = (1.6 - frac * 1.2).clamp(0.4, 1.6);
        s += d * w * scarcity;
        let v = projected.entry(k.to_string()).or_insert(def.start);
        *v = (*v + d.round() as i32).clamp(def.min, def.max);
    }
    s
}

/// Heuristic value of a choice: weighted meter deltas plus a steep penalty
/// for approaching a fail line. Delayed effects are discounted.
fn score(game: &Game, c: &Choice, effects: &Effects, policy: Policy) -> f64 {
    let mut projected = game.meter_values();
    let add = |effects: &Effects, factor: f64, projected: &mut BTreeMap<String, i32>| {
        factor * score_effects(game, effects, policy, projected)
    };
    let mut s = add(effects, 1.0, &mut projected);
    for d in &c.delayed {
        s += add(&d.effects, 0.6 * d.chance as f64, &mut projected);
    }
    for r in c.if_right.values() {
        s += add(&r.effects, 0.6 * 0.5, &mut projected);
    }
    if let Some((h, chance)) = game.hindsight(c) {
        s += add(&h.effects, 0.6 * chance as f64, &mut projected);
    }
    for cb in game.active_callbacks(c) {
        s += add(&cb.effects, 1.0, &mut projected);
        for d in &cb.delayed {
            s += add(&d.effects, 0.6 * d.chance as f64, &mut projected);
        }
    }
    s - danger(game, &projected)
}

/// Steep penalty for each meter `projected` leaves near its fail line.
fn danger(game: &Game, projected: &BTreeMap<String, i32>) -> f64 {
    let mut s = 0.0;
    for m in game.content.meters() {
        let v = projected.get(&m.id).copied().unwrap_or(m.start);
        let gap = match (m.fail_below, m.fail_above) {
            (Some(lo), _) if v - lo < 15 => Some(v - lo),
            (_, Some(hi)) if hi - v < 15 => Some(hi - v),
            _ => None,
        };
        if let Some(g) = gap {
            let g = g.max(0) as f64;
            s += (15.0 - g).powi(2) * 0.4;
        }
    }
    s
}
