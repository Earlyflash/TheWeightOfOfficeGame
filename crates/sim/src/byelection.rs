//! By-elections (#242): once a term one of your party's seats falls vacant
//! and one region votes. Two ministers tell you beforehand how it will go,
//! each with their own spin; then the voters say who was right.
//!
//! The vote is the general election's model for that one region
//! ([`crate::election::regions`]), moved by what you decided (`byelection`
//! on the options of the by-election's paper) and by a mood of its own. The
//! seat changes hands, but losing it never brings a government down, and the
//! next general election starts afresh.
//!
//! When and where are drawn by an [`Rng`] of their own, from the game seed
//! and the term, so they never move the game's random stream. Content is
//! `[election.byelection]` in `world.toml`; without it there are none, and
//! there are none in a scenario with a goal.

use crate::content::{Agenda, Content, Slant};
use crate::election::{self, Count};
use crate::game::{Game, LogEntry, TurnReport};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Set by the last by-election your own candidate stood in.
pub const WON: &str = "byelection_won";
pub const LOST: &str = "byelection_lost";

/// What the by-election's paper can say of it: the seat, and the coalition
/// partner you could stand aside for.
pub(crate) const TAGS: [&str; 2] = ["{seat}", "{partner}"];

/// Leads (points of the vote) that part "you lose it badly", "you lose it",
/// "too close to call", "you hold it" and "you hold it comfortably".
const STEPS: [f32; 4] = [-10.0, -3.0, 3.0, 10.0];

/// `[election.byelection]` in `world.toml`.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ByelectionConfig {
    /// First and last turn of the term (counted from 1) it can fall on.
    pub turns: [u32; 2],
    /// The paper it puts on your desk.
    pub dilemma: String,
    /// Approval points governments lose, or gain, at every by-election.
    #[serde(default)]
    pub midterm: f32,
    /// The vote's own swing: up to this many approval points either way.
    #[serde(default)]
    pub noise: f32,
    /// How much of the smaller parties' vote (0-1) goes to whoever can beat
    /// your side: with one seat at stake, people vote to send a message.
    #[serde(default)]
    pub rally: f32,
    /// How much of your vote follows your advice (0-1) when you stand aside
    /// for a partner. The rest stays at home.
    #[serde(default)]
    pub transfer: f32,
    /// How far an utterly crooked minister bends your lead, in points.
    #[serde(default)]
    pub spin: f32,
    /// Fewest and most people who vote.
    pub ballots: [u32; 2],
    /// Added to the result when losing the seat costs you your majority.
    pub independent: String,
    /// The two ministers who tell you how it will go.
    pub forecasts: Vec<ForecastDef>,
    pub seats: Vec<SeatDef>,
}

/// A minister who tells you your chances, from the worst news to the best.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ForecastDef {
    pub advisor: String,
    pub lines: [String; 5],
}

/// A seat that can fall vacant.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SeatDef {
    pub name: String,
    /// The region it is in, whose voters decide it.
    pub region: String,
    /// Why it is vacant: opens the paper.
    pub vacancy: String,
}

/// `byelection` on an option of the by-election's paper.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields, default)]
pub struct ByelectionMove {
    /// Approval points it adds to your candidate's chances.
    pub lift: f32,
    /// Your party doesn't stand, and backs a coalition partner's candidate.
    /// Only offered when you govern with one.
    pub stand_aside: bool,
}

/// What a minister told you before polling day.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Forecast {
    pub advisor: String,
    pub name: String,
    /// Your lead as they put it, in points of the vote.
    pub lead: f32,
}

/// A by-election that has been held.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Byelection {
    pub turn: u32,
    /// Counted from 1.
    pub term: u32,
    pub seat: String,
    pub region: String,
    /// Votes per party, in the same order as [`Count::parties`].
    pub votes: Vec<u32>,
    /// Whose candidate you backed: 0 = your own, else the partner's index.
    pub backed: usize,
    pub winner: usize,
    /// How many votes your side won by, or (below zero) lost by.
    pub margin: i32,
    pub forecasts: Vec<Forecast>,
    /// Your party's seats, and your government's, before and after.
    pub yours: [u32; 2],
    pub government: [u32; 2],
    pub majority: u32,
    /// It cost you your majority, and an independent has promised to keep
    /// you in office.
    pub independent: bool,
}

impl Byelection {
    pub fn held(&self) -> bool {
        self.margin > 0
    }

    /// Your own candidate stood.
    pub fn contested(&self) -> bool {
        self.backed == 0
    }

    /// The result in one line.
    pub fn headline(&self, content: &Content) -> String {
        let by = votes(self.margin.unsigned_abs());
        let seat = &self.seat;
        match (self.contested(), self.held()) {
            (true, true) => format!("You hold {seat} by {by}"),
            (true, false) => format!(
                "You lose {seat} to {} by {by}",
                party_name(content, self.winner)
            ),
            (false, true) => format!(
                "{} wins {seat} for your side by {by}",
                party_name(content, self.backed)
            ),
            (false, false) => format!(
                "Your side loses {seat} to {} by {by}",
                party_name(content, self.winner)
            ),
        }
    }

    /// What the ministers said, beside what happened. Empty if your own
    /// candidate didn't stand, as that is what they spoke of.
    pub fn reckoning(&self) -> String {
        const SAID: [&str; 5] = [
            "you'd lose it badly",
            "you'd lose it",
            "it was too close to call",
            "you'd hold it",
            "you'd hold it comfortably",
        ];
        if !self.contested() {
            return String::new();
        }
        let said: Vec<String> = (self.forecasts.iter())
            .map(|f| format!("{} said {}", f.name, SAID[step(f.lead)]))
            .collect();
        if said.is_empty() {
            return String::new();
        }
        let did = if self.held() { "held" } else { "lost" };
        let by = votes(self.margin.unsigned_abs());
        format!("{}. You {did} it by {by}.", said.join(". "))
    }

    /// What it does to parliament.
    pub fn arithmetic(&self, content: &Content) -> String {
        let [before, after] = self.yours;
        let total = content.world.election.seats;
        let mut out = if before == after {
            format!("Your party still has {after} of the {total} seats.")
        } else {
            format!("Your party goes from {before} to {after} of the {total} seats.")
        };
        if self.independent
            && let Some(cfg) = &content.world.election.byelection
        {
            let note = cfg.independent.trim();
            out = format!(
                "{out} That leaves your government on {}, short of the {} it needs. {note}",
                self.government[1], self.majority
            );
        }
        out
    }
}

/// "1 vote", "1,204 votes".
fn votes(n: u32) -> String {
    format!("{} {}", grouped(n), if n == 1 { "vote" } else { "votes" })
}

/// "1,204".
pub fn grouped(n: u32) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// The name of the party at `index` in [`Count::parties`].
pub fn party_name(content: &Content, index: usize) -> &str {
    let el = &content.world.election;
    match index.checked_sub(1) {
        None => &el.party,
        Some(i) => (el.parties.get(i)).map_or("the opposition", |p| p.name.as_str()),
    }
}

/// Which of the five forecasts a lead is.
fn step(lead: f32) -> usize {
    STEPS.iter().filter(|s| lead >= **s).count()
}

/// The best-placed party other than `side`, the first on a tie.
fn rival<T: PartialOrd + Copy>(votes: &[T], side: usize) -> usize {
    let mut best = usize::from(side == 0);
    for (i, v) in votes.iter().enumerate() {
        if i != side && *v > votes[best] {
            best = i;
        }
    }
    best
}

/// One seat, first past the post: `share` of the vote of every party that
/// can't win goes to the one that can beat `side`.
fn rally(votes: &mut [f32], side: usize, share: f32) {
    let best = rival(votes, side);
    for i in 0..votes.len() {
        if i != side && i != best {
            let moved = votes[i] * share;
            votes[i] -= moved;
            votes[best] += moved;
        }
    }
}

impl Content {
    /// This content with by-elections, or without, whatever `world.toml`
    /// says. It gets its own [`Content::version`], so saves and replays never
    /// cross the switch.
    pub fn without_byelections(mut self) -> Content {
        self.world.election.byelection = None;
        self.refresh_version();
        self
    }

    /// `text` with the by-election's tags filled in for `seat`.
    fn fill_seat(&self, text: &str, seat: &SeatDef, partner: Option<usize>) -> String {
        let partner = partner.map_or("your partners", |p| party_name(self, p));
        text.replace(TAGS[0], &seat.name).replace(TAGS[1], partner)
    }

    /// The by-election's tags filled in outside a game.
    pub(crate) fn name_first_seat(&self, text: &str) -> String {
        let cfg = self.world.election.byelection.as_ref();
        match cfg.and_then(|c| c.seats.first()) {
            Some(seat) => self.fill_seat(text, seat, None),
            None => text.to_string(),
        }
    }
}

impl Game {
    fn byelection_config(&self) -> Option<&ByelectionConfig> {
        let cfg = self.content.world.election.byelection.as_ref()?;
        let on = self.content.goal().is_none()
            && !self.state.opposition
            && self.content.dilemma(&cfg.dilemma).is_some();
        on.then_some(cfg)
    }

    /// The turn of this term its by-election falls on (counted from 0), and
    /// the seat. The same every time it is asked.
    fn vacancy(&self) -> Option<(u32, &SeatDef)> {
        let cfg = self.byelection_config()?;
        let draw = |term: u32| {
            let mut rng = self.byelection_rng(term, 0);
            let [first, last] = cfg.turns;
            let turns = u64::from(last.saturating_sub(first)) + 1;
            let turn = first.saturating_sub(1) + rng.below(turns) as u32;
            (turn, rng.next_u64())
        };
        let term = self.term();
        let (turn, _) = draw(term);
        // Each term's seat is another one, until they have all been vacant.
        let mut left: Vec<&SeatDef> = Vec::new();
        let mut seat = None;
        for t in 1..=term {
            if left.is_empty() {
                left = cfg.seats.iter().collect();
            }
            let n = left.len().max(1) as u64;
            let pick = (draw(t).1 % n) as usize;
            if pick < left.len() {
                seat = Some(left.remove(pick));
            }
        }
        Some((turn, seat?))
    }

    fn byelection_rng(&self, term: u32, salt: u64) -> Rng {
        Rng::new(
            self.state.seed
                ^ u64::from(term).wrapping_mul(0xD6E8_FEB8_6659_FD93)
                ^ salt.wrapping_mul(0x9E37_79B9_7F4A_7C15)
                ^ 0xB1E1_EC71_0000_0242,
        )
    }

    /// The by-election's paper, if it reaches your desk this turn.
    pub(crate) fn byelection_due(&self) -> Option<String> {
        let (turn, _) = self.vacancy()?;
        let term = self.term();
        let held = self.state.byelections.iter().any(|b| b.term == term);
        let n = self.content.world.game.turns_per_term.max(1);
        (!held && self.state.turn % n == turn)
            .then(|| Some(self.byelection_config()?.dilemma.clone()))
            .flatten()
    }

    /// `text` with the by-election's tags filled in.
    pub(crate) fn name_seat(&self, text: &str) -> String {
        if !TAGS.iter().any(|t| text.contains(t)) {
            return text.to_string();
        }
        match self.vacancy() {
            Some((_, seat)) => self.content.fill_seat(text, seat, self.standing_partner()),
            None => self.content.name_first_seat(text),
        }
    }

    /// Whether the paper on your desk is the by-election's.
    pub fn byelection_pending(&self) -> bool {
        self.byelection_config()
            .is_some_and(|c| self.state.current.as_deref() == Some(c.dilemma.as_str()))
    }

    /// How the vacant seat's region would vote now, party by party, with
    /// `lift` approval points on top.
    fn region_votes(&self, seat: &SeatDef, lift: f32) -> Option<Vec<f32>> {
        let midterm = self.byelection_config()?.midterm;
        let all = self.projected_regions(midterm + lift);
        Some(all.into_iter().find(|r| r.id == seat.region)?.votes)
    }

    /// The coalition partner best placed in the vacant seat's region, as an
    /// index into [`Count::parties`]. `None` when you govern alone.
    pub fn standing_partner(&self) -> Option<usize> {
        if !self.state.flags.contains("coalition") {
            return None;
        }
        let (_, seat) = self.vacancy()?;
        let votes = self.region_votes(seat, 0.0)?;
        let parties = &self.content.world.election.parties;
        let mut best: Option<usize> = None;
        for (i, p) in parties.iter().enumerate() {
            let partner = self.state.flags.contains(&format!("partner_{}", p.id));
            if partner && best.is_none_or(|b| votes[i + 1] > votes[b]) {
                best = Some(i + 1);
            }
        }
        best
    }

    /// What your ministers say your chances are, before you decide what to
    /// do. Each bends the truth as they do in their briefings.
    pub fn byelection_forecasts(&self) -> Vec<Forecast> {
        let (Some(cfg), Some((_, seat))) = (self.byelection_config(), self.vacancy()) else {
            return Vec::new();
        };
        let Some(mut votes) = self.region_votes(seat, 0.0) else {
            return Vec::new();
        };
        rally(&mut votes, 0, cfg.rally);
        let lead = votes[0] - votes[rival(&votes, 0)];
        (cfg.forecasts.iter().enumerate())
            .filter(|(_, f)| self.in_cabinet(&f.advisor))
            .map(|(i, f)| {
                let rosy = self.agenda(&f.advisor) == Agenda::Plotter
                    || self.seat_slant(&f.advisor) == Slant::Rosy;
                let mut rng = self.byelection_rng(self.term(), 1 + i as u64);
                let size = cfg.spin * self.shading(&f.advisor) * (0.5 + 0.5 * rng.unit() as f32);
                Forecast {
                    advisor: f.advisor.clone(),
                    name: self.minister_name(&f.advisor).to_string(),
                    lead: if rosy { lead + size } else { lead - size },
                }
            })
            .collect()
    }

    /// The by-election's paper opens with why the seat is vacant and closes
    /// with what the two ministers make of your chances.
    pub(crate) fn byelection_briefing(&self) -> (Option<String>, Vec<String>) {
        if !self.byelection_pending() {
            return (None, Vec::new());
        }
        let vacancy = (self.vacancy()).map(|(_, s)| s.vacancy.trim().to_string());
        let defs = self.byelection_config().map_or(&[][..], |c| &c.forecasts);
        let lines = self
            .byelection_forecasts()
            .iter()
            .filter_map(|f| {
                let def = defs.iter().find(|d| d.advisor == f.advisor)?;
                Some(def.lines[step(f.lead)].trim().to_string())
            })
            .collect();
        (vacancy, lines)
    }

    /// Parliament as it stands: the last election's, or the one you took
    /// office with, with every by-election since.
    pub fn parliament(&self) -> Count {
        let last = self.state.elections.last();
        let mut count = match last.and_then(|e| e.count.clone()) {
            Some(c) => c,
            None => {
                let mut c = election::count(&self.content, &self.opening_approvals(), 0.0);
                // Whom you governed with then was never settled.
                c.coalition.clear();
                c
            }
        };
        let term = last.map_or(0, |e| e.term);
        for b in self.state.byelections.iter().filter(|b| b.term > term) {
            change_hands(&mut count, b.winner);
        }
        count
    }

    /// Polling day, on the terms you chose. Called after `stance`'s effects
    /// have landed, with the forecasts you heard before them.
    pub(crate) fn hold_byelection(
        &mut self,
        stance: &ByelectionMove,
        partner: Option<usize>,
        forecasts: Vec<Forecast>,
        report: &mut TurnReport,
    ) {
        let content = Arc::clone(&self.content);
        let (Some(cfg), Some((_, seat))) = (&content.world.election.byelection, self.vacancy())
        else {
            return;
        };
        let seat = seat.clone();
        let mut rng = self.byelection_rng(self.term(), 100);
        let mood = rng.symmetric(cfg.noise);
        let [few, many] = cfg.ballots;
        let ballots = few + rng.below(u64::from(many.saturating_sub(few)) + 1) as u32;
        let Some(mut share) = self.region_votes(&seat, stance.lift + mood) else {
            return;
        };
        let backed = partner.filter(|_| stance.stand_aside).unwrap_or(0);
        if backed > 0 {
            share[backed] += share[0] * cfg.transfer;
            share[0] = 0.0;
        }
        rally(&mut share, backed, cfg.rally);
        let sum: f32 = share.iter().sum();
        let mut votes: Vec<u32> = share
            .iter()
            .map(|s| (s / sum.max(1.0) * ballots as f32).round() as u32)
            .collect();
        let other = rival(&votes, backed);
        if votes[backed] == votes[other] {
            // A dead heat: one more ballot turns up.
            votes[backed] += 1;
        }
        let margin = votes[backed] as i32 - votes[other] as i32;
        let winner = if margin > 0 { backed } else { other };

        let before = self.parliament();
        let mut after = before.clone();
        change_hands(&mut after, winner);
        let government = [before.coalition_seats(), after.coalition_seats()];
        let result = Byelection {
            turn: self.state.turn,
            term: self.term(),
            seat: seat.name,
            region: seat.region,
            votes,
            backed,
            winner,
            margin,
            forecasts,
            yours: [before.yours().seats, after.yours().seats],
            government,
            majority: before.majority,
            independent: government[0] >= before.majority && government[1] < before.majority,
        };
        self.state.flags.remove(WON);
        self.state.flags.remove(LOST);
        if result.contested() {
            let flag = if result.held() { WON } else { LOST };
            self.state.flags.insert(flag.to_string());
        }
        self.state.log.push(LogEntry {
            turn: self.state.turn,
            text: format!("By-election: {}.", result.headline(&content)),
            changes: Default::default(),
            origin: None,
            proven_right: Vec::new(),
        });
        self.state.byelections.push(result.clone());
        report.byelection = Some(result);
    }
}

/// One of your seats goes to the party at `winner`.
fn change_hands(count: &mut Count, winner: usize) {
    if count.parties[0].seats == 0 || winner >= count.parties.len() {
        return;
    }
    count.parties[0].seats -= 1;
    count.parties[winner].seats += 1;
}

/// What is wrong with `[election.byelection]` and the paper it uses.
pub(crate) fn check(c: &Content, err: &mut impl FnMut(String, String)) {
    let el = &c.world.election;
    let paper = el.byelection.as_ref().map(|b| b.dilemma.as_str());
    for d in c.dilemmas.iter().filter(|d| Some(d.id.as_str()) != paper) {
        let loc = format!("dilemma '{}'", d.id);
        if d.options.iter().any(|o| o.byelection.is_some()) {
            err(
                loc.clone(),
                "only the by-election's paper has `byelection` on its options".into(),
            );
        }
        let json = serde_json::to_string(d).unwrap_or_default();
        if let Some(t) = TAGS.iter().find(|t| json.contains(**t)) {
            err(
                loc,
                format!("{t} is only filled in on the by-election's paper"),
            );
        }
    }
    let Some(b) = &el.byelection else {
        return;
    };
    let mut bad = |m: String| err("world.election.byelection".into(), m);
    let [first, last] = b.turns;
    // A scenario with a goal has none, however short its terms.
    let fits = last < c.world.game.turns_per_term || c.goal().is_some();
    if first < 2 || first > last || !fits {
        bad("turns must run from 2 or later to before the term's last".into());
    }
    let [few, many] = b.ballots;
    if few < 1000 || few > many {
        bad("ballots must be [fewest, most], 1000 or more".into());
    }
    let shares = [b.rally, b.transfer];
    if shares.iter().any(|s| !(0.0..=1.0).contains(s)) || b.noise < 0.0 || b.spin < 0.0 {
        bad("rally and transfer must be 0-1, and noise and spin can't be negative".into());
    }
    if b.independent.trim().is_empty() {
        bad("needs `independent`, for when the seat costs you your majority".into());
    }
    if b.forecasts.len() != 2 || b.forecasts[0].advisor == b.forecasts[1].advisor {
        bad("needs forecasts from two different ministers".into());
    }
    for f in &b.forecasts {
        if c.advisor(&f.advisor).is_none() {
            bad(format!("forecast from unknown minister '{}'", f.advisor));
        }
        if f.lines.iter().any(|l| l.trim().is_empty()) {
            bad(format!("empty forecast line for '{}'", f.advisor));
        }
    }
    if b.seats.is_empty() {
        bad("needs at least one seat".into());
    }
    for s in &b.seats {
        if !el.regions.iter().any(|r| r.id == s.region) {
            bad(format!(
                "seat '{}' in unknown region '{}'",
                s.name, s.region
            ));
        }
        if s.name.trim().is_empty() || s.vacancy.trim().is_empty() {
            bad("a seat needs a name and a vacancy".into());
        }
    }
    let Some(d) = c.dilemma(&b.dilemma) else {
        bad(format!("unknown dilemma '{}'", b.dilemma));
        return;
    };
    if !d.followup_only || d.once || d.deferrable || !d.requires.is_empty() {
        bad(format!(
            "'{}' must be followup_only, repeatable, not deferrable and without `requires`",
            d.id
        ));
    }
    if d.options.iter().any(|o| o.byelection.is_none()) {
        bad(format!("every option of '{}' needs `byelection`", d.id));
    }
    let own = |o: &&crate::content::Choice| {
        o.requires.is_empty() && !o.byelection.as_ref().is_some_and(|m| m.stand_aside)
    };
    if d.options.iter().filter(own).count() < 2 {
        bad(format!(
            "'{}' needs two options for a leader who governs alone",
            d.id
        ));
    }
    if std::iter::once(&d.title)
        .chain(d.options.iter().map(|o| &o.label))
        .any(|t| TAGS.iter().any(|tag| t.contains(tag)))
    {
        bad(format!("a title or label of '{}' has a tag in it", d.id));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn votes_read_as_in_a_paper() {
        assert_eq!(votes(1), "1 vote");
        assert_eq!(votes(312), "312 votes");
        assert_eq!(votes(1204), "1,204 votes");
        assert_eq!(votes(21_020), "21,020 votes");
    }

    #[test]
    fn a_lead_is_one_of_five_forecasts() {
        let steps: Vec<usize> = [-20.0, -5.0, 0.0, 5.0, 20.0].map(step).into();
        assert_eq!(steps, [0, 1, 2, 3, 4]);
    }

    #[test]
    fn the_smaller_parties_help_whoever_can_win() {
        let mut v = [40.0, 30.0, 20.0, 10.0];
        rally(&mut v, 0, 0.5);
        assert_eq!(v, [40.0, 45.0, 10.0, 5.0]);
    }

    #[test]
    fn the_rival_is_the_best_of_the_others() {
        assert_eq!(rival(&[40.0, 20.0, 30.0], 0), 2);
        assert_eq!(rival(&[40.0, 20.0, 30.0], 2), 0);
        assert_eq!(rival(&[5, 7, 7], 0), 1);
    }
}
