//! Static checks over content. This is the first gate for any automated
//! change: errors block merging, warnings are surfaced in the PR.

use crate::content::{
    Content, Delayed, Difficulty, GoalTarget, MeterDef, PollBy, Requirements, Scenario, Stance,
    UnlockAt,
};
use crate::electorate::TRAITS;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet, HashMap};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
    Warning,
}

#[derive(Debug, Clone, Serialize)]
pub struct Issue {
    pub severity: Severity,
    pub location: String,
    pub message: String,
}

pub const MAX_TEXT_CHARS: usize = 700;
pub const MAX_LABEL_CHARS: usize = 60;
pub const MAX_OPTIONS: usize = 5;
/// Longest a ministry's `remit` may be, so the Ministries overview fits.
pub const REMIT_MAX: usize = 160;

pub fn validate(c: &Content) -> Vec<Issue> {
    let mut out = Vec::new();
    let mut err = |loc: String, msg: String| {
        out.push(Issue {
            severity: Severity::Error,
            location: loc,
            message: msg,
        })
    };

    let cfg = &c.world.game;
    if cfg.turns_per_term == 0 || cfg.terms == 0 {
        err(
            "world.game".into(),
            "turns_per_term and terms must be > 0".into(),
        );
    }
    let [lo, hi] = cfg.month_gap;
    if lo == 0 || lo > cfg.months_per_turn || cfg.months_per_turn > hi {
        err(
            "world.game".into(),
            format!(
                "month_gap [{lo}, {hi}] must satisfy 1 <= min <= months_per_turn ({}) <= max",
                cfg.months_per_turn
            ),
        );
    }

    // Elections: parties must point at real factions and be able to win seats.
    let el = &c.world.election;
    if el.seats == 0 {
        err("world.election".into(), "seats must be > 0".into());
    }
    if !(el.conversion > 0.0 && el.conversion <= 1.0) {
        err(
            "world.election".into(),
            "conversion must be in (0, 1]".into(),
        );
    }
    if !(0..=100).contains(&el.honeymoon) {
        err(
            "world.election".into(),
            "honeymoon must be within 0..=100".into(),
        );
    }
    let mut party_ids = BTreeSet::new();
    for p in &el.parties {
        let loc = format!("party '{}'", p.id);
        if !is_ident(&p.id) || p.id == crate::election::YOUR_PARTY {
            err(
                loc.clone(),
                format!(
                    "party ids must be snake_case and not '{}'",
                    crate::election::YOUR_PARTY
                ),
            );
        }
        if !party_ids.insert(p.id.as_str()) {
            err(loc.clone(), "duplicate party id".into());
        }
        if p.appeal.is_empty() || p.appeal.values().all(|w| *w <= 0.0) {
            err(
                loc.clone(),
                "needs a positive appeal to some faction".into(),
            );
        }
        for (f, w) in &p.appeal {
            if !c.world.factions.iter().any(|m| &m.id == f) {
                err(loc.clone(), format!("appeal to unknown faction '{f}'"));
            } else if c.world.factions.iter().any(|m| &m.id == f && !m.votes()) {
                err(loc.clone(), format!("appeal to '{f}', which has no votes"));
            }
            if *w < 0.0 {
                err(loc.clone(), format!("negative appeal to '{f}'"));
            }
        }
        for (t, w) in &p.appeal_traits {
            if !TRAITS.iter().any(|(id, _)| id == t) {
                err(loc.clone(), format!("appeal_traits on unknown trait '{t}'"));
            }
            if *w < 0.0 {
                err(loc.clone(), format!("negative appeal_traits on '{t}'"));
            }
        }
        if p.partner_min.is_some_and(|m| !(0.0..=100.0).contains(&m)) {
            err(loc.clone(), "partner_min must be 0-100".into());
        }
        if let Some(d) = &p.deal {
            check_deal(c, &loc, d, &mut err);
            if !d.seat.is_empty() {
                match c.world.advisors.iter().find(|a| a.id == d.seat) {
                    None => err(
                        loc.clone(),
                        format!("deal seat '{}' is not a cabinet seat", d.seat),
                    ),
                    Some(a) if !a.successors.iter().any(|s| s.party == p.id) => err(
                        loc.clone(),
                        format!(
                            "deal seat '{}' needs a successor with party = \"{}\"",
                            d.seat, p.id
                        ),
                    ),
                    Some(_) => {}
                }
            }
        } else if el.forming.is_some() && p.partner_min.is_some() {
            err(
                loc,
                "a party that can partner you needs a `deal` when [election.forming] is set".into(),
            );
        }
    }
    if let Some(f) = &el.forming {
        let loc = "world.election.forming".to_string();
        if f.court_margin < 0.0 {
            err(loc.clone(), "court_margin can't be negative".into());
        }
        if f.court_factor < 1.0 {
            err(loc.clone(), "court_factor must be >= 1".into());
        }
        if !f.minority.ask.trim().is_empty() || !f.minority.effects.is_empty() {
            check_deal(c, &format!("{loc}.minority"), &f.minority, &mut err);
        }
        if f.refuse_text.trim().is_empty() {
            err(loc, "refuse_text is required".into());
        }
    }
    if let Some(o) = &el.opposition {
        let loc = "world.election.opposition".to_string();
        if o.min_seats == 0 || o.min_seats > el.seats {
            err(
                loc.clone(),
                format!("min_seats must be 1-{} (the seats in parliament)", el.seats),
            );
        }
        if o.offer.trim().is_empty() || o.ending_text.trim().is_empty() {
            err(loc.clone(), "offer and ending_text are required".into());
        }
        match c.dilemma(&o.dilemma) {
            None => err(loc, format!("unknown dilemma '{}'", o.dilemma)),
            Some(d) if !d.followup_only || d.deferrable => err(
                loc,
                format!(
                    "dilemma '{}' must be followup_only and not deferrable, so it only comes up in opposition",
                    o.dilemma
                ),
            ),
            Some(_) => {}
        }
    }

    // Regions: real factions, and every faction's voters add up to its
    // weight so the regions add up to the national vote.
    if !el.regions.is_empty() {
        let mut region_ids = BTreeSet::new();
        let mut keys = BTreeSet::new();
        for r in &el.regions {
            let loc = format!("region '{}'", r.id);
            if !is_ident(&r.id) || !region_ids.insert(r.id.as_str()) {
                err(loc.clone(), "region ids must be unique snake_case".into());
            }
            if r.key == '.' || r.key.is_whitespace() || !keys.insert(r.key) {
                err(loc.clone(), "key must be unique and not '.'".into());
            }
            if r.voters.values().all(|v| *v <= 0.0) {
                err(loc.clone(), "needs some voters".into());
            }
            for (f, v) in &r.voters {
                if !c.world.factions.iter().any(|m| &m.id == f) {
                    err(loc.clone(), format!("voters of unknown faction '{f}'"));
                }
                if *v < 0.0 {
                    err(loc.clone(), format!("negative voters for '{f}'"));
                }
            }
            if !el.map.iter().any(|row| row.contains(r.key)) {
                err(loc, format!("key '{}' is not on the map", r.key));
            }
        }
        for f in &c.world.factions {
            let total: f32 = el.regions.iter().filter_map(|r| r.voters.get(&f.id)).sum();
            if (total - f.weight).abs() > 0.001 {
                err(
                    format!("faction '{}'", f.id),
                    format!(
                        "its voters across the regions add up to {total}, not its weight {}",
                        f.weight
                    ),
                );
            }
        }
    }
    let width = el.map.first().map_or(0, |r| r.chars().count());
    for (i, row) in el.map.iter().enumerate() {
        let loc = format!("world.election.map row {}", i + 1);
        if row.chars().count() != width {
            err(loc.clone(), "every row must be the same length".into());
        }
        for ch in row.chars().filter(|ch| *ch != '.') {
            if !el.regions.iter().any(|r| r.key == ch) {
                err(loc.clone(), format!("'{ch}' is not a region's key"));
                break;
            }
        }
    }

    crate::electorate::check(c, &mut err);

    // Unique ids across meters, advisors and dilemmas.
    let mut ids: HashMap<&str, &str> = HashMap::new();
    let all_ids = c
        .world
        .stats
        .iter()
        .map(|m| (m.id.as_str(), "stat"))
        .chain(c.world.factions.iter().map(|m| (m.id.as_str(), "faction")))
        .chain(TRAITS.iter().map(|(id, _)| (*id, "trait")))
        .chain(c.world.advisors.iter().map(|a| (a.id.as_str(), "advisor")))
        .chain(c.world.policies.iter().map(|p| (p.id.as_str(), "policy")))
        .chain(c.world.projects.iter().map(|p| (p.id.as_str(), "project")))
        .chain(c.dilemmas.iter().map(|d| (d.id.as_str(), "dilemma")));
    for (id, kind) in all_ids {
        if !is_ident(id) {
            err(
                format!("{kind} '{id}'"),
                "ids must be lowercase snake_case".into(),
            );
        }
        if let Some(prev) = ids.insert(id, kind) {
            err(
                format!("{kind} '{id}'"),
                format!("duplicate id (also a {prev})"),
            );
        }
    }

    for m in c.meters() {
        if m.drift_every == 0 {
            err(
                format!("meter '{}'", m.id),
                "drift_every must be >= 1".into(),
            );
        }
        if m.min >= m.max {
            err(format!("meter '{}'", m.id), "min must be < max".into());
        }
        if m.start < m.min || m.start > m.max {
            err(
                format!("meter '{}'", m.id),
                "start outside [min, max]".into(),
            );
        }
        if m.fail_below.is_some_and(|t| m.start <= t) || m.fail_above.is_some_and(|t| m.start >= t)
        {
            err(
                format!("meter '{}'", m.id),
                "start is already past a fail line".into(),
            );
        }
        if !m.bands.is_empty() {
            let mut seen = BTreeSet::new();
            if !(2..=6).contains(&m.bands.len()) {
                err(
                    format!("meter '{}'", m.id),
                    "bands needs 2 to 6 words".into(),
                );
            }
            if m.bands
                .iter()
                .any(|b| b.trim().is_empty() || !seen.insert(b))
            {
                err(
                    format!("meter '{}'", m.id),
                    "bands must be non-empty and distinct".into(),
                );
            }
        }
        if (m.fail_below.is_some() || m.fail_above.is_some()) && m.fail_text.trim().is_empty() {
            err(
                format!("meter '{}'", m.id),
                "fail line set but fail_text is empty".into(),
            );
        }
        let warns = m.danger_advisor.is_some() || !m.danger_text.trim().is_empty();
        if warns && m.fail_below.is_none() && m.fail_above.is_none() {
            err(
                format!("meter '{}'", m.id),
                "danger_advisor/danger_text need a fail line".into(),
            );
        }
        if let Some(a) = &m.danger_advisor {
            if c.advisor(a).is_none() {
                err(
                    format!("meter '{}'", m.id),
                    format!("danger_advisor '{a}' is not an advisor"),
                );
            }
            if m.danger_text.trim().is_empty() {
                err(
                    format!("meter '{}'", m.id),
                    "danger_advisor set but danger_text is empty".into(),
                );
            }
        }
    }
    for (at, message) in crate::accounts::check(c) {
        err(at, message);
    }
    for (at, message) in crate::classified::check(c) {
        err(at, message);
    }
    for (at, message) in crate::capital::check(c) {
        err(at, message);
    }
    for (at, message) in crate::policies::check(c) {
        err(at, message);
    }
    for (at, message) in crate::questions::check(c) {
        err(at, message);
    }
    for (at, message) in crate::inquiry::check(c) {
        err(at, message);
    }
    for (at, message) in crate::projects::check(c) {
        err(at, message);
    }
    let cab = &c.world.cabinet;
    for (k, v) in &cab.reshuffle_effects {
        if c.meter(k).is_none() {
            err(
                "world.cabinet".into(),
                format!("reshuffle effect on unknown meter '{k}'"),
            );
        }
        if *v > 0 {
            err(
                "world.cabinet".into(),
                format!("reshuffle effect on '{k}' is positive; a reshuffle only costs"),
            );
        }
    }
    if cab.votes_per_term > c.world.game.turns_per_term {
        err(
            "world.cabinet".into(),
            format!(
                "votes_per_term is {}; there are only {} turns in a term",
                cab.votes_per_term, c.world.game.turns_per_term
            ),
        );
    }
    if cab.votes_per_term > 0 && cab.vote_effects.is_empty() {
        err(
            "world.cabinet".into(),
            "vote_effects must not be empty; letting the cabinet decide has to cost something"
                .into(),
        );
    }
    for (k, v) in &cab.vote_effects {
        if c.meter(k).is_none() {
            err(
                "world.cabinet".into(),
                format!("vote effect on unknown meter '{k}'"),
            );
        }
        if !(-20..=0).contains(v) {
            err(
                "world.cabinet".into(),
                format!("vote effect on '{k}' is {v}; it must be between -20 and 0"),
            );
        }
        if cab.vote_why.get(k).is_none_or(|w| w.trim().is_empty()) {
            err(
                "world.cabinet".into(),
                format!("vote effect on '{k}' has no vote_why"),
            );
        }
    }
    if !(-100..=0).contains(&cab.move_grudge) {
        err(
            "world.cabinet".into(),
            format!(
                "move_grudge is {}; it must be between -100 and 0 (being moved only costs)",
                cab.move_grudge
            ),
        );
    }
    if !(0..=20).contains(&cab.proven_right_confidence) {
        err(
            "world.cabinet".into(),
            format!(
                "proven_right_confidence is {}; it must be between 0 and 20 (a small, only positive boost)",
                cab.proven_right_confidence
            ),
        );
    }
    for a in &c.world.advisors {
        if cab.proven_right_confidence > 0 && a.proven_right.len() < 2 {
            err(
                format!("world.advisors.{}", a.id),
                "needs at least two proven_right lines while cabinet.proven_right_confidence is on"
                    .into(),
            );
        }
        if a.proven_right.iter().any(|l| l.trim().is_empty()) {
            err(
                format!("world.advisors.{}", a.id),
                "has an empty proven_right line".into(),
            );
        }
        if !a.reactions.is_empty() {
            for (pool, lines) in a.reactions.pools() {
                if lines.len() < 2 || lines.iter().any(|l| l.trim().is_empty()) {
                    err(
                        format!("world.advisors.{}.reactions.{pool}", a.id),
                        "needs at least two non-empty lines once a seat has reactions".into(),
                    );
                }
            }
        }
    }
    if cab.reshuffles_per_term > 0 && !c.world.advisors.iter().any(|a| !a.successors.is_empty()) {
        err(
            "world.cabinet".into(),
            "reshuffles_per_term is set but no minister has a successor to bring in".into(),
        );
    }
    for k in cab.resignation_effects.keys() {
        if c.meter(k).is_none() {
            err(
                "world.cabinet".into(),
                format!("resignation effect on unknown meter '{k}'"),
            );
        }
    }
    if cab.disloyal_after > 0 && cab.disloyal_below <= cab.resign_below + 1 {
        err(
            "world.cabinet".into(),
            "disloyal_below must be above resign_below + 1, or ministers resign before they can turn".into(),
        );
    }
    if cab.loyal_after > 0 && !(1..=100).contains(&cab.loyal_above) {
        err(
            "world.cabinet".into(),
            "loyal_above must be within 1..=100".into(),
        );
    }
    if cab.disloyal_after > 0 && cab.loyal_after > 0 && cab.disloyal_below >= cab.loyal_above {
        err(
            "world.cabinet".into(),
            "disloyal_below must be below loyal_above".into(),
        );
    }
    if !cab.agendas.is_empty() && cab.agendas.values().all(|w| *w == 0) {
        err(
            "world.cabinet".into(),
            "agendas has no non-zero weight; remove it to make every minister a loyalist".into(),
        );
    }
    // Briefed values (#240): honesty in range, briefs on real meters, each
    // meter on at most one brief, and once anyone briefs, every meter does.
    let meter_ids: Vec<&str> = c
        .world
        .stats
        .iter()
        .chain(&c.world.factions)
        .map(|m| m.id.as_str())
        .collect();
    let mut briefed: BTreeMap<&str, &str> = BTreeMap::new();
    for a in &c.world.advisors {
        let loc = format!("advisor '{}'", a.id);
        if !(0..=100).contains(&a.honesty) {
            err(loc.clone(), format!("honesty {} must be 0-100", a.honesty));
        }
        for m in &a.briefs {
            if !meter_ids.contains(&m.as_str()) {
                err(loc.clone(), format!("briefs unknown meter '{m}'"));
            } else if let Some(other) = briefed.insert(m, &a.id) {
                err(
                    loc.clone(),
                    format!("meter '{m}' is already on '{other}''s brief"),
                );
            }
        }
    }
    if let Some(d) = &c.world.dossier {
        check_dossier(d, &mut |m| err("world.dossier".into(), m));
    }
    // Ministries overview (#97): a short remit, cares on real meters, and
    // once any ministry has a remit, every one does.
    let any_remit = c.world.advisors.iter().any(|a| !a.remit.trim().is_empty());
    for a in &c.world.advisors {
        let loc = format!("advisor '{}'", a.id);
        if any_remit && a.remit.trim().is_empty() {
            err(
                loc.clone(),
                "has no remit (every ministry needs one once any has)".into(),
            );
        }
        if a.remit.chars().count() > REMIT_MAX {
            err(
                loc.clone(),
                format!(
                    "remit is {} chars; keep it under {REMIT_MAX}",
                    a.remit.chars().count()
                ),
            );
        }
        let mut seen = BTreeSet::new();
        for m in &a.cares {
            if !meter_ids.contains(&m.as_str()) {
                err(loc.clone(), format!("cares about unknown meter '{m}'"));
            } else if !seen.insert(m) {
                err(loc.clone(), format!("cares lists '{m}' twice"));
            }
        }
    }
    if !briefed.is_empty() {
        for m in &meter_ids {
            if !briefed.contains_key(m) {
                err(
                    format!("meter '{m}'"),
                    "is claimed by no minister's briefs".into(),
                );
            }
        }
    }
    let bc = &c.world.briefings;
    let ok = [bc.max_skew, bc.loyalist, bc.careerist, bc.plotter]
        .iter()
        .all(|m| m.is_finite() && *m >= 0.0)
        && bc.low_confidence_widen.is_finite()
        && bc.low_confidence_widen >= 1.0;
    if !ok {
        err(
            "world.briefings".into(),
            "max_skew and agenda multipliers must be >= 0 and low_confidence_widen >= 1".into(),
        );
    }
    for a in &c.world.advisors {
        if a.confidence <= cab.resign_below {
            err(
                format!("advisor '{}'", a.id),
                "starts at or below resign_below".into(),
            );
        }
        for (i, s) in a.successors.iter().enumerate() {
            let loc = format!("advisor '{}' successor {}", a.id, i + 1);
            if s.name.trim().is_empty() || s.bio.trim().is_empty() {
                err(loc.clone(), "needs a name and a one-line bio".into());
            }
            if let Some(h) = s.honesty.filter(|h| !(0..=100).contains(h)) {
                err(loc.clone(), format!("honesty {h} must be 0-100"));
            }
            if !(-3..=3).contains(&s.leaning) {
                err(loc.clone(), format!("leaning {} must be -3..3", s.leaning));
            }
            if s.leaning != 0 && s.bias.trim().is_empty() {
                err(
                    loc.clone(),
                    "a leaning needs a bias to show the player".into(),
                );
            }
            if let Some(k) = &s.unlock {
                check_key(c, k, &loc, &mut err);
                // They'd be missing from the deal that names the seat.
                if !s.party.is_empty() {
                    err(loc.clone(), "a coalition minister can't be locked".into());
                }
            }
            if !s.party.is_empty()
                && !c
                    .world
                    .election
                    .parties
                    .iter()
                    .any(|p| p.id == s.party && p.deal.as_ref().is_some_and(|d| d.seat == a.id))
            {
                err(
                    loc.clone(),
                    format!(
                        "party '{}' has no deal giving it this seat (`seat = \"{}\"`)",
                        s.party, a.id
                    ),
                );
            }
            if s.confidence.unwrap_or(a.confidence) <= cab.resign_below {
                err(loc, "starts at or below resign_below".into());
            }
        }
    }
    // Polls: tighter tiers must cost more, and no poll may pay you, so
    // buying certainty is always a trade and never a free win.
    let polls = &c.world.polls;
    if !polls.tiers.is_empty() && polls.stale_after == 0 {
        err("world.polls".into(), "stale_after must be >= 1".into());
    }
    let mut tier_ids = BTreeSet::new();
    let mut prev: Option<(f32, i32)> = None;
    for t in &polls.tiers {
        let loc = format!("poll tier '{}'", t.id);
        if !is_ident(&t.id) || !tier_ids.insert(t.id.as_str()) {
            err(
                loc.clone(),
                "ids must be unique lowercase snake_case".into(),
            );
        }
        if t.name.trim().is_empty() {
            err(loc.clone(), "name is empty".into());
        }
        if !(t.margin > 0.0 && t.margin <= 25.0) {
            err(loc.clone(), "margin must be in (0, 25]".into());
        }
        for (k, v) in &t.cost {
            if c.meter(k).is_none() {
                err(loc.clone(), format!("cost on unknown meter '{k}'"));
            }
            if *v > 0 {
                err(loc.clone(), format!("cost on '{k}' must not be positive"));
            }
        }
        let price: i32 = t.cost.values().map(|v| -v).sum();
        if let Some((m, p)) = prev
            && (t.margin >= m || price <= p)
        {
            err(
                loc.clone(),
                "list tiers loosest first; each must be tighter and cost more".into(),
            );
        }
        prev = Some((t.margin, price));
    }
    // A breakdown costs extra, so the national poll stays the cheapest.
    for (i, b) in polls.breakdowns.iter().enumerate() {
        let loc = format!("poll breakdown '{}'", b.name);
        if b.name.trim().is_empty() {
            err(loc.clone(), "name is empty".into());
        }
        if polls.breakdowns[..i].iter().any(|x| x.by == b.by) {
            err(loc.clone(), "each `by` may be listed once".into());
        }
        let nothing_to_split = match b.by {
            PollBy::Nation => Some("every poll is national already"),
            PollBy::Region if c.world.election.regions.is_empty() => Some("there are no regions"),
            PollBy::Wealth if c.world.electorate.wealth.is_empty() => {
                Some("there are no wealth bands")
            }
            _ => None,
        };
        if let Some(why) = nothing_to_split {
            err(loc.clone(), why.into());
        }
        for (k, v) in &b.cost {
            if c.meter(k).is_none() {
                err(loc.clone(), format!("cost on unknown meter '{k}'"));
            }
            if *v > 0 {
                err(loc.clone(), format!("cost on '{k}' must not be positive"));
            }
        }
        if b.cost.values().all(|v| *v >= 0) {
            err(loc, "must cost more than the national poll".into());
        }
    }
    // "Sleep on it": waiting must cost something and never pay.
    let df = &c.world.defer;
    if df.in_turns > 0 {
        if df.cost.is_empty() || df.cost.values().all(|v| *v == 0) {
            err("world.defer".into(), "cost must not be empty".into());
        }
        if df.escalate < 1.0 {
            err("world.defer".into(), "escalate must be >= 1".into());
        }
        if df.text.trim().is_empty() || df.returning_text.trim().is_empty() {
            err(
                "world.defer".into(),
                "text and returning_text are required".into(),
            );
        }
    }
    for (k, v) in &df.cost {
        if c.meter(k).is_none() {
            err("world.defer".into(), format!("cost on unknown meter '{k}'"));
        }
        if *v > 0 {
            err(
                "world.defer".into(),
                format!("cost on '{k}' must not be positive"),
            );
        }
        if df.why.get(k).is_none_or(|w| w.trim().is_empty()) {
            err("world.defer".into(), format!("cost on '{k}' has no why"));
        }
    }
    // Summits (#209): an `away` option hands a turn to the deputy, who
    // needs a memo for their temperament; election cards can't send you away.
    let dep = &c.world.deputy;
    let mut sends_away = false;
    for d in &c.dilemmas {
        for (i, o) in d.options.iter().enumerate() {
            if !o.away {
                continue;
            }
            sends_away = true;
            if d.campaign || d.speech {
                err(
                    format!("dilemma '{}' option {}", d.id, i + 1),
                    "campaign and speech cards can't send you away".into(),
                );
            }
        }
    }
    for m in crate::evenings::check_memos(c, &dep.title, &dep.memos, sends_away) {
        err("world.deputy".into(), m);
    }
    for m in crate::evenings::check(c) {
        err("world.evenings".into(), m);
    }
    for d in &c.dilemmas {
        // A pack's picture was checked as it loaded (see `crate::packs`).
        let Some(img) = d.image.as_ref().filter(|i| !c.art.contains_key(*i)) else {
            continue;
        };
        let loc = format!("dilemma '{}'", d.id);
        let path = std::path::Path::new(img);
        let tidy = path
            .components()
            .all(|p| matches!(p, std::path::Component::Normal(_)));
        if !tidy || !img.starts_with("events/") || !img.ends_with(".png") {
            err(
                loc,
                format!(
                    "image '{img}' must be a PNG under events/, e.g. events/{}.png",
                    d.id
                ),
            );
        } else if let Some(root) = &c.root
            && !root.join(path).is_file()
        {
            err(
                loc,
                format!("image '{img}' not found in the content folder"),
            );
        }
    }
    for d in &c.dilemmas {
        let Some(x) = &d.deferred else {
            continue;
        };
        let loc = format!("dilemma '{}'", d.id);
        if !d.deferrable {
            err(
                loc.clone(),
                "has a [deferred] block but deferrable = false".into(),
            );
        }
        if x.text.trim().is_empty() {
            err(loc.clone(), "[deferred] text is empty".into());
        }
        if x.text.chars().count() > MAX_TEXT_CHARS {
            err(loc.clone(), "[deferred] text is too long".into());
        }
        if x.escalate.is_some_and(|e| e < 1.0) {
            err(loc, "[deferred] escalate must be >= 1".into());
        }
    }
    for d in &c.dilemmas {
        let Some(u) = &d.urgent else {
            continue;
        };
        let loc = format!("dilemma '{}'", d.id);
        if !(5..=120).contains(&u.seconds) {
            err(loc.clone(), "urgent seconds must be 5..=120".into());
        }
        if d.deferrable {
            err(
                loc.clone(),
                "urgent dilemmas must set deferrable = false".into(),
            );
        }
        if u.text.trim().is_empty() {
            err(loc.clone(), "urgent text is empty".into());
        }
        if u.text.chars().count() > MAX_TEXT_CHARS {
            err(loc.clone(), "urgent text is too long".into());
        }
        match u
            .default_option
            .checked_sub(1)
            .and_then(|i| d.options.get(i))
        {
            None => err(
                loc,
                format!(
                    "urgent default_option {} is not an option (1..={})",
                    u.default_option,
                    d.options.len()
                ),
            ),
            Some(o) if !o.requires.is_empty() => err(
                loc,
                "urgent default_option must have no requires (it must always be available)".into(),
            ),
            Some(_) => {}
        }
    }
    for f in &c.world.factions {
        let loc = format!("faction '{}'", f.id);
        if f.weight < 0.0 {
            err(loc, "weight can't be negative".into());
        } else if !f.votes() {
            // An institution. It has to matter some other way.
            if f.fail_below.is_none() && f.fail_above.is_none() {
                err(
                    loc.clone(),
                    "has no weight, so no votes: give it one, or a fail line".into(),
                );
            }
            if !f.stances.is_empty() || !f.wealth.is_empty() {
                err(
                    loc,
                    "stances and wealth are for factions with votes (a weight)".into(),
                );
            }
        }
    }
    if !c.world.factions.is_empty() && !c.world.factions.iter().any(|f| f.votes()) {
        err("world".into(), "no faction has any votes (a weight)".into());
    }
    for a in &c.world.advisors {
        if let Some(f) = &a.faction
            && !c.world.factions.iter().any(|x| &x.id == f)
        {
            err(
                format!("advisor '{}'", a.id),
                format!("unknown faction '{f}'"),
            );
        }
    }

    // Flags that can ever be set (by options, callbacks, delayed effects or
    // resignations), flags that are ever read, and referenced followups.
    let mut settable: BTreeSet<String> = BTreeSet::new();
    let mut read: BTreeSet<String> = BTreeSet::new();
    for a in &c.world.advisors {
        settable.insert(format!("resigned_{}", a.id));
        if cab.reshuffles_per_term > 0 && !a.successors.is_empty() {
            settable.insert(format!("sacked_{}", a.id));
        }
        if cab.disloyal_after > 0 {
            settable.insert(format!("disloyal_{}", a.id));
        }
        if cab.loyal_after > 0 {
            settable.insert(format!("loyal_{}", a.id));
        }
    }
    if cab.votes_per_term * c.world.game.terms >= 2 {
        settable.insert(crate::vote::RULE_BY_CABINET.to_string());
    }
    for sc in &c.scenarios {
        settable.extend(sc.flags.iter().cloned());
    }
    // Set after a won election when you govern with partners.
    if c.world
        .election
        .parties
        .iter()
        .any(|p| p.partner_min.is_some())
    {
        settable.insert("coalition".into());
    }
    for p in &c.world.election.parties {
        if p.partner_min.is_some() {
            settable.insert(format!("partner_{}", p.id));
        }
    }
    if c.world.election.byelection.is_some() {
        settable.insert(crate::byelection::WON.into());
        settable.insert(crate::byelection::LOST.into());
    }
    // Set when you form a government after a hung parliament.
    if let Some(f) = &c.world.election.forming {
        settable.extend(f.court_flags.iter().cloned());
        settable.extend(f.minority.set_flags.iter().cloned());
    }
    for p in &c.world.election.parties {
        if let Some(d) = &p.deal {
            settable.extend(d.set_flags.iter().cloned());
        }
    }
    // The hidden leaker (see `crate::leaks`).
    for id in cab.leaks.pairs.iter().flat_map(|p| &p.suspects) {
        for kind in ["leaker", "leak_clue", "leaker_gone"] {
            settable.insert(format!("{kind}_{id}"));
        }
    }
    let mut note_reads = |r: &Requirements| {
        read.extend(r.flags.iter().cloned());
        read.extend(r.not_flags.iter().cloned());
        read.extend(r.any_flags.iter().cloned());
    };
    for d in &c.dilemmas {
        note_reads(&d.requires);
        d.callbacks.iter().for_each(|cb| note_reads(&cb.requires));
        for a in d.briefings.iter().flat_map(|b| &b.accounts) {
            settable.extend(a.set_flags.iter().cloned());
        }
        for o in &d.options {
            note_reads(&o.requires);
            settable.extend(o.set_flags.iter().cloned());
            settable.extend(o.promise.iter().map(|p| p.flag.clone()));
            for dl in &o.delayed {
                note_reads(&dl.requires);
                settable.extend(dl.set_flags.iter().cloned());
            }
            for cb in &o.callbacks {
                note_reads(&cb.requires);
                settable.extend(cb.set_flags.iter().cloned());
                for dl in &cb.delayed {
                    note_reads(&dl.requires);
                    settable.extend(dl.set_flags.iter().cloned());
                }
            }
        }
    }
    for q in &c.world.question_time.question {
        note_reads(&q.requires);
        note_reads(&q.fair);
    }
    settable.extend(crate::questions::flags(c).cloned());
    settable.extend(crate::classified::flags(c));
    settable.extend(crate::inquiry::flags(c));
    for st in &c.world.newsroom.story {
        note_reads(&st.requires);
        settable.extend(st.set_flags.iter().cloned());
    }
    for x in c.crises() {
        note_reads(&x.requires);
        x.push.iter().for_each(|p| note_reads(&p.requires));
        for end in [&x.won, &x.lost, &x.backed_out] {
            settable.extend(end.set_flags.iter().cloned());
        }
    }
    for m in &c.world.newsroom.moves {
        settable.extend(m.set_flags.iter().cloned());
    }
    let papers = c.press.template.iter().chain(&c.press.opening);
    papers.for_each(|t| note_reads(&t.requires));
    c.voices.line.iter().for_each(|l| note_reads(&l.requires));
    read.extend(
        c.dilemmas
            .iter()
            .flat_map(|d| d.options.iter())
            .flat_map(|o| o.breaks.iter().cloned()),
    );
    if let Some(i) = &c.world.inheritance {
        // What undoes an inherited decision matters to the next career.
        read.extend(i.carry.iter().flat_map(|d| d.unless.iter().cloned()));
    }
    crate::inheritance::check(c, &settable, &mut |m| err("[inheritance]".into(), m));
    if let Some(i) = &c.world.inheritance {
        settable.extend(
            i.carry
                .iter()
                .map(|d| crate::inheritance::inherited(&d.flag)),
        );
        settable.insert(crate::inheritance::COUNTRY.into());
    }
    for f in crate::projects::flags(c) {
        if !settable.insert(f.clone()) {
            err(
                format!("flag '{f}'"),
                "only the project it is named after sets it".into(),
            );
        }
    }
    crate::background::check(c, &settable, &mut err);
    for (loc, m) in crate::posts::check(c) {
        err(loc, m);
    }
    crate::byelection::check(c, &mut err);
    for (loc, m) in crate::subjects::check(c) {
        err(loc, m);
    }
    let backgrounds = &c.leader_choices.background;
    settable.extend(backgrounds.iter().map(|b| crate::background::flag(&b.id)));
    check_scenarios(c, &read, &settable, &mut err);
    let settable_ref: BTreeSet<&str> = settable.iter().map(String::as_str).collect();
    let settable = settable_ref;
    // Put on the desk by something other than an option.
    let summoned: BTreeSet<&str> = c
        .scenarios
        .iter()
        .filter_map(|s| s.opens_with.as_deref())
        .chain(
            c.world
                .newsroom
                .story
                .iter()
                .filter_map(|s| s.dilemma.as_deref()),
        )
        .chain(
            c.world
                .election
                .opposition
                .iter()
                .map(|o| o.dilemma.as_str()),
        )
        .chain((c.world.election.byelection.iter()).map(|b| b.dilemma.as_str()))
        .chain(cab.leaks.pairs.iter().map(|p| p.dilemma.as_str()))
        .chain((cab.leaks.overruled > 0).then_some(cab.leaks.caught.as_str()))
        .collect();
    let crisis_papers = crate::crisis::papers(c);
    let referenced: BTreeSet<&str> = c
        .dilemmas
        .iter()
        .flat_map(|d| d.options.iter())
        .filter_map(|o| o.followup.as_deref())
        .chain(summoned.iter().copied())
        .chain(crisis_papers.iter().copied())
        .collect();
    check_newsroom(c, &settable, &mut err);
    let papers = [
        ("template", &c.press.template),
        ("opening", &c.press.opening),
    ];
    for (kind, list) in papers {
        for (i, t) in list.iter().enumerate() {
            let loc = format!("press {kind} {}", i + 1);
            check_reqs(c, &t.requires, &settable, &loc, &mut err);
        }
    }
    for (i, l) in c.voices.line.iter().enumerate() {
        let loc = format!("voices line {} ({})", i + 1, l.name);
        check_reqs(c, &l.requires, &settable, &loc, &mut err);
    }
    for q in &c.world.question_time.question {
        let loc = format!("question time '{}'", q.id);
        check_reqs(c, &q.requires, &settable, &loc, &mut err);
        check_reqs(c, &q.fair, &settable, &loc, &mut err);
    }
    check_leaks(c, &settable, &read, &mut err);
    check_bureau(c, &settable, &mut err);
    for (loc, m) in crate::crisis::check(c) {
        err(loc, m);
    }
    for x in c.crises() {
        let loc = format!("crisis '{}'", x.id);
        check_reqs(c, &x.requires, &settable, &loc, &mut err);
        for p in &x.push {
            check_reqs_in(c, &p.requires, &settable, &loc, true, &mut err);
        }
    }

    let mut warnings = Vec::new();
    let mut warn = |loc: String, msg: String| {
        warnings.push(Issue {
            severity: Severity::Warning,
            location: loc,
            message: msg,
        })
    };

    // Decisions nothing ever remembers.
    for f in &settable {
        // The sim sets these for every minister; content needn't read all.
        let sim_set = [
            "resigned_",
            "sacked_",
            "disloyal_",
            "loyal_",
            "partner_",
            "was_",
            "project_",
            crate::inquiry::FLAG_PREFIX,
        ];
        let known = *f == crate::vote::RULE_BY_CABINET // for the history books
            || *f == crate::leaks::TOLERATED // the sim reads these two
            || *f == crate::leaks::TRAP_SPRUNG
            || (c.world.bureau.is_some() // the sim holds the bulletin back
                && [crate::bureau::HELD, crate::bureau::RELEASED].contains(f))
            || sim_set.iter().any(|p| f.starts_with(p));
        if !read.contains(*f) && !known {
            warn(
                format!("flag '{f}'"),
                "set but never read by any requirement or callback (dangling decision)".into(),
            );
        }
    }

    for id in crate::subjects::unused(c) {
        let loc = format!("subject '{id}'");
        warn(loc, "no dilemma or crisis is about it".into());
    }

    let mut promise_flags: BTreeSet<&str> = BTreeSet::new();
    for d in &c.dilemmas {
        let in_crisis = crisis_papers.contains(d.id.as_str());
        let loc = format!("dilemma '{}' ({})", d.id, d.source.display());
        if d.title.trim().is_empty() || d.text.trim().is_empty() {
            err(loc.clone(), "title and text are required".into());
        }
        if d.text.chars().count() > MAX_TEXT_CHARS {
            warn(
                loc.clone(),
                format!("text is over {MAX_TEXT_CHARS} chars; may not fit the card"),
            );
        }
        if d.options.len() < 2 {
            err(loc.clone(), "needs at least 2 options".into());
        }
        if d.options.len() > MAX_OPTIONS {
            err(loc.clone(), format!("more than {MAX_OPTIONS} options"));
        }
        if let Some(a) = &d.advisor
            && c.advisor(a).is_none()
        {
            err(loc.clone(), format!("unknown advisor '{a}'"));
        }
        if !d.once && d.cooldown == 0 {
            warn(
                loc.clone(),
                "repeatable dilemma with cooldown 0 may repeat constantly".into(),
            );
        }
        if let Some(k) = &d.unlock {
            check_key(c, k, &loc, &mut err);
            if summoned.contains(d.id.as_str()) {
                err(
                    loc.clone(),
                    "can't be locked: a scenario, the opposition or a news story brings it up"
                        .into(),
                );
            }
        }
        if d.campaign && (d.deferrable || d.followup_only) {
            err(
                loc.clone(),
                "campaign cards must set deferrable = false and not be followup_only".into(),
            );
        }
        if d.speech && (d.deferrable || d.followup_only || d.campaign) {
            err(
                loc.clone(),
                "speech cards must set deferrable = false, and be neither followup_only nor campaign cards"
                    .into(),
            );
        }
        if d.followup_only && !referenced.contains(d.id.as_str()) {
            warn(
                loc.clone(),
                "followup_only but no option leads here (unreachable)".into(),
            );
        }
        check_reqs_in(c, &d.requires, &settable, &loc, in_crisis, &mut err);
        for cb in &d.callbacks {
            check_reqs_in(c, &cb.requires, &settable, &loc, in_crisis, &mut err);
            if cb.text.trim().is_empty() {
                err(loc.clone(), "briefing callback needs text".into());
            }
            if cb.requires.is_empty() {
                err(
                    loc.clone(),
                    "briefing callback without requires always shows; put it in text".into(),
                );
            }
            if !cb.effects.is_empty() || !cb.delayed.is_empty() || !cb.set_flags.is_empty() {
                err(
                    loc.clone(),
                    "briefing callbacks are text only; put effects on an option callback".into(),
                );
            }
        }

        let gated = |o: &crate::content::Choice| !o.requires.is_empty() || o.raids_project;
        if !d.options.is_empty() && d.options.iter().all(gated) {
            warn(
                loc.clone(),
                "every option has requirements; at least one should always be available".into(),
            );
        }

        crate::background::check_options(c, d, &loc, &mut err);

        let advisors_heard: BTreeSet<&str> = d
            .options
            .iter()
            .flat_map(|o| o.advice.iter().map(|a| a.advisor.as_str()))
            .collect();
        if advisors_heard.len() < 2 {
            err(
                loc.clone(),
                "at least two ministers must weigh in (a cabinet disagrees)".into(),
            );
        }

        for (i, o) in d.options.iter().enumerate() {
            let oloc = format!("{loc} option {}", i + 1);
            if o.label.trim().is_empty() {
                err(oloc.clone(), "label is required".into());
            }
            if o.label.chars().count() > MAX_LABEL_CHARS {
                warn(oloc.clone(), format!("label over {MAX_LABEL_CHARS} chars"));
            }
            if o.outcome.trim().is_empty() {
                warn(
                    oloc.clone(),
                    "no outcome text; the player gets no narrative".into(),
                );
            }
            for k in o.effects.keys() {
                if c.meter(k).is_none() {
                    err(oloc.clone(), format!("effect on unknown meter '{k}'"));
                }
                if o.why.get(k).is_none_or(|w| w.trim().is_empty()) {
                    err(
                        oloc.clone(),
                        format!(
                            "effect on '{k}' has no `why` (every consequence must be explained)"
                        ),
                    );
                }
            }
            for k in o.why.keys() {
                if !o.effects.contains_key(k) {
                    err(oloc.clone(), format!("`why` for '{k}' but no effect on it"));
                }
            }

            // Advice: someone must argue against every option.
            let mut seen_adv = BTreeSet::new();
            for a in &o.advice {
                if c.advisor(&a.advisor).is_none() {
                    err(
                        oloc.clone(),
                        format!("advice from unknown advisor '{}'", a.advisor),
                    );
                }
                if !seen_adv.insert(a.advisor.as_str()) {
                    err(
                        oloc.clone(),
                        format!("'{}' advises twice on one option", a.advisor),
                    );
                }
                if a.text.trim().is_empty() {
                    err(oloc.clone(), "advice needs text".into());
                }
            }
            if !(-3..=3).contains(&o.lean) {
                err(
                    oloc.clone(),
                    "lean must be between -3 (left) and 3 (right)".into(),
                );
            }
            for k in o.confidence.keys() {
                let leaker = k == crate::leaks::LEAKER && cab.leaks.overruled > 0;
                if c.advisor(k).is_none() && !leaker {
                    err(
                        oloc.clone(),
                        format!("confidence effect on unknown advisor '{k}'"),
                    );
                }
            }
            if !o.advice.iter().any(|a| a.stance == Stance::Against) {
                err(
                    oloc.clone(),
                    "no minister argues against this option (every option needs an opponent)"
                        .into(),
                );
            }

            let mut all_delayed: Vec<&Delayed> = o.delayed.iter().collect();
            for cb in &o.callbacks {
                check_reqs_in(c, &cb.requires, &settable, &oloc, in_crisis, &mut err);
                if cb.requires.is_empty() {
                    err(
                        oloc.clone(),
                        "option callback without requires; use effects".into(),
                    );
                }
                if cb.text.trim().is_empty() {
                    err(
                        oloc.clone(),
                        "callback needs text explaining the link to the past".into(),
                    );
                }
                for k in cb.effects.keys() {
                    if c.meter(k).is_none() {
                        err(
                            oloc.clone(),
                            format!("callback effect on unknown meter '{k}'"),
                        );
                    }
                }
                all_delayed.extend(cb.delayed.iter());
            }
            for dl in &all_delayed {
                if (dl.in_turns == 0) == (dl.in_months == 0) {
                    err(
                        oloc.clone(),
                        "delayed needs exactly one of in_turns or in_months (>= 1)".into(),
                    );
                }
                if !(dl.chance > 0.0 && dl.chance <= 1.0) {
                    err(oloc.clone(), "delayed.chance must be in (0, 1]".into());
                }
                if dl.text.trim().is_empty() {
                    err(
                        oloc.clone(),
                        "delayed effect has no text; the player won't know why".into(),
                    );
                }
                check_reqs_in(c, &dl.requires, &settable, &oloc, in_crisis, &mut err);
                for k in dl.effects.keys() {
                    if c.meter(k).is_none() {
                        err(
                            oloc.clone(),
                            format!("delayed effect on unknown meter '{k}'"),
                        );
                    }
                }
            }
            if o.followup_in_months > 0 && o.followup.is_none() {
                err(oloc.clone(), "followup_in_months without a followup".into());
            }
            if let Some(f) = &o.followup {
                if c.dilemma(f).is_none() {
                    err(oloc.clone(), format!("followup to unknown dilemma '{f}'"));
                } else if c
                    .dilemma(f)
                    .is_some_and(|n| n.unlock.is_some() && n.unlock != d.unlock)
                {
                    // A followup is queued by id, whatever is unlocked.
                    err(
                        oloc.clone(),
                        format!(
                            "followup '{f}' is locked, but this dilemma doesn't wait for the same win"
                        ),
                    );
                } else if f == &d.id {
                    err(oloc.clone(), "followup to itself".into());
                }
            }
            check_reqs_in(c, &o.requires, &settable, &oloc, in_crisis, &mut err);
            if let Some(p) = &o.promise {
                if !d.campaign {
                    err(
                        oloc.clone(),
                        "promises are made on campaign cards only".into(),
                    );
                }
                if !is_ident(&p.flag) || !promise_flags.insert(p.flag.as_str()) {
                    err(
                        oloc.clone(),
                        format!("promise flag '{}' must be unique snake_case", p.flag),
                    );
                }
                if p.text.trim().is_empty() {
                    err(
                        oloc.clone(),
                        "promise needs text for when it is broken".into(),
                    );
                }
                if p.effects.values().all(|v| *v >= 0) {
                    err(
                        oloc.clone(),
                        "breaking a promise must cost something".into(),
                    );
                }
                for (k, v) in &p.effects {
                    if c.meter(k).is_none() {
                        err(oloc.clone(), format!("promise cost on unknown meter '{k}'"));
                    }
                    if *v > 0 {
                        err(
                            oloc.clone(),
                            format!("promise cost on '{k}' must not be positive"),
                        );
                    }
                    if p.why.get(k).is_none_or(|w| w.trim().is_empty()) {
                        err(oloc.clone(), format!("promise cost on '{k}' has no why"));
                    }
                }
            }
            for f in &o.breaks {
                if c.promise(f).is_none() {
                    err(
                        oloc.clone(),
                        format!("breaks '{f}', which no campaign option promises"),
                    );
                }
            }

            // No free lunches: some cost must exist, now, later or via the past.
            let has_cost = o.raids_project
                || o.at_once().values().any(|v| *v < 0)
                || all_delayed
                    .iter()
                    .any(|d| d.effects.values().any(|v| *v < 0))
                || o.callbacks
                    .iter()
                    .any(|cb| cb.effects.values().any(|v| *v < 0));
            if !has_cost {
                err(
                    oloc.clone(),
                    "free lunch: this option costs nothing, now or later".into(),
                );
            }
        }
    }
    check_history(c, &settable, &mut err, &mut warnings);
    crate::own_memoir::check(c, &mut |m| err("own_memoir".into(), m));
    check_press(c, &mut err);
    check_leader(c, &mut err);
    check_voices(c, &mut err);
    for d in &c.dilemmas {
        for (a, b) in pareto_dominated(c, d) {
            warnings.push(Issue {
                severity: Severity::Warning,
                location: format!("dilemma '{}' ({})", d.id, d.source.display()),
                message: format!(
                    "option {} is at least as good as option {} on every meter (no real trade-off)",
                    a + 1,
                    b + 1
                ),
            });
        }
    }
    out.extend(warnings);
    let translations = crate::translation::check(c, &out);
    out.extend(translations);
    out
}

/// Pairs (a, b) where option a is >= option b on every meter and strictly
/// better on one. Only "plain" options (no delays/flags/followups) are
/// compared, and only when every meter is higher-is-better.
pub fn pareto_dominated(c: &Content, d: &crate::content::Dilemma) -> Vec<(usize, usize)> {
    if c.meters().any(|m| m.fail_above.is_some()) {
        return Vec::new();
    }
    let plain = |o: &crate::content::Choice| {
        o.delayed.is_empty()
            && o.set_flags.is_empty()
            && o.clear_flags.is_empty()
            && o.followup.is_none()
            && o.crisis.is_none()
            && !o.raids_project
            && o.requires.is_empty()
            && o.callbacks.is_empty()
            && o.promise.is_none()
            && o.breaks.is_empty()
            && o.if_right.is_empty()
            && d.classified.is_none()
    };
    let mut out = Vec::new();
    for (i, a) in d.options.iter().enumerate() {
        for (j, b) in d.options.iter().enumerate() {
            if i == j || !plain(a) || !plain(b) {
                continue;
            }
            let keys: BTreeSet<&String> = a.effects.keys().chain(b.effects.keys()).collect();
            let get =
                |o: &crate::content::Choice, k: &String| o.effects.get(k).copied().unwrap_or(0);
            let ge = keys.iter().all(|k| get(a, k) >= get(b, k));
            let gt = keys.iter().any(|k| get(a, k) > get(b, k));
            if ge && gt {
                out.push((i, j));
            }
        }
    }
    out
}

fn check_reqs(
    c: &Content,
    r: &Requirements,
    settable: &BTreeSet<&str>,
    loc: &str,
    err: &mut impl FnMut(String, String),
) {
    check_reqs_in(c, r, settable, loc, false, err);
}

/// [`check_reqs`]; `in_crisis` = they are only read while a crisis runs, so
/// they may ask how it stands.
fn check_reqs_in(
    c: &Content,
    r: &Requirements,
    settable: &BTreeSet<&str>,
    loc: &str,
    in_crisis: bool,
    err: &mut impl FnMut(String, String),
) {
    for k in r.min.keys().chain(r.max.keys()) {
        // "Wait until no crisis runs" makes sense anywhere.
        let no_crisis = !r.min.contains_key(k) && r.max.get(k) == Some(&0);
        let known = in_crisis && crate::crisis::KEYS.contains(&k.as_str())
            || k == crate::crisis::SEVERITY && no_crisis
            || k == crate::projects::STAGE && !c.world.projects.is_empty();
        if c.meter(k).is_none() && !known {
            err(
                loc.to_string(),
                format!("requirement on unknown meter '{k}'"),
            );
        }
    }
    for f in &r.flags {
        if !settable.contains(f.as_str()) {
            err(
                loc.to_string(),
                format!("requires flag '{f}' which no option ever sets (unreachable)"),
            );
        }
    }
    if !r.any_flags.is_empty() && !r.any_flags.iter().any(|f| settable.contains(f.as_str())) {
        err(
            loc.to_string(),
            "any_flags lists no flag that any option ever sets (unreachable)".into(),
        );
    }
    if let (Some(a), Some(b)) = (r.min_turn, r.max_turn)
        && a > b
    {
        err(loc.to_string(), "min_turn > max_turn".into());
    }
    if r.min_turn.is_some_and(|t| t >= c.total_turns()) {
        err(
            loc.to_string(),
            "min_turn is beyond the end of the game".into(),
        );
    }
}

/// `history.toml`: three voices with titles, fragments with unique ids and
/// three distinct texts, real endings, flags and meters, and an opening and
/// a verdict that fit every game so no account comes out empty.
fn check_history(
    c: &Content,
    settable: &BTreeSet<&str>,
    err: &mut impl FnMut(String, String),
    warnings: &mut Vec<Issue>,
) {
    use crate::legacy::{ENDING_KINDS, Part, Voice};
    let h = &c.history;
    if h.fragment.is_empty() {
        return;
    }
    for v in Voice::ALL {
        if h.voice(v).title.trim().is_empty() {
            err("history".into(), format!("voice {v:?} needs a title"));
        }
    }
    let mut ids = BTreeSet::new();
    for f in &h.fragment {
        let loc = format!("history fragment '{}'", f.id);
        if !is_ident(&f.id) || !ids.insert(f.id.as_str()) {
            err(loc.clone(), "ids must be unique and snake_case".into());
        }
        let texts: Vec<&str> = Voice::ALL.iter().map(|v| f.text(*v).trim()).collect();
        if texts.iter().any(|t| t.is_empty()) {
            err(
                loc.clone(),
                "needs biographer, opposition and textbook text".into(),
            );
        } else if texts[0] == texts[1] || texts[1] == texts[2] || texts[0] == texts[2] {
            err(
                loc.clone(),
                "the three voices must tell it differently".into(),
            );
        }
        for t in &texts {
            let known = ["{country}", "{quarters}", "{lean}"];
            let left = known
                .iter()
                .fold(c.leader_text(t, false), |s, tag| s.replace(tag, ""));
            if left.contains(['{', '}']) {
                err(loc.clone(), format!("unknown placeholder in '{t}'"));
            }
        }
        if texts.iter().any(|t| t.chars().count() > 400) {
            warnings.push(Issue {
                severity: Severity::Warning,
                location: loc.clone(),
                message: "a text is over 400 chars; keep fragments to a paragraph".into(),
            });
        }
        for e in &f.endings {
            let ok = ENDING_KINDS.contains(&e.as_str())
                || e.strip_prefix("collapse:").is_some_and(|m| {
                    c.meter(m)
                        .is_some_and(|d| d.fail_below.is_some() || d.fail_above.is_some())
                })
                || e.strip_prefix("lost_election:term")
                    .and_then(|n| n.parse::<u32>().ok())
                    .is_some_and(|n| n >= 1 && n <= c.world.game.terms)
                || matches!(
                    e.as_str(),
                    "scenario:failed" | "scenario:met" | "scenario:gold"
                );
            if !ok {
                err(loc.clone(), format!("unknown ending '{e}'"));
            }
        }
        check_reqs(c, &f.requires, settable, &loc, err);
    }
    for kind in ENDING_KINDS {
        let covered = h.fragment.iter().any(|f| {
            f.part == Part::Opening
                && f.requires.is_empty()
                && (f.endings.is_empty() || f.endings.iter().any(|e| e == kind))
        });
        if !covered {
            err(
                "history".into(),
                format!("no unconditional opening for the '{kind}' ending"),
            );
        }
    }
    if !h
        .fragment
        .iter()
        .any(|f| f.part == Part::Verdict && f.requires.is_empty() && f.endings.is_empty())
    {
        err(
            "history".into(),
            "needs an unconditional verdict as a fallback".into(),
        );
    }
}

/// A way into government (a party's deal, or minority rule): it says what
/// it costs, every effect is on a real meter and has a why.
fn check_deal(
    c: &Content,
    loc: &str,
    d: &crate::content::Deal,
    err: &mut impl FnMut(String, String),
) {
    if d.ask.trim().is_empty() || d.text.trim().is_empty() {
        err(loc.to_string(), "a deal needs an `ask` and a `text`".into());
    }
    if d.effects.is_empty() {
        err(loc.to_string(), "a deal needs a price (`effects`)".into());
    }
    for k in d.effects.keys() {
        if c.meter(k).is_none() {
            err(
                loc.to_string(),
                format!("deal effect on unknown meter '{k}'"),
            );
        } else if d.why.get(k).is_none_or(|w| w.trim().is_empty()) {
            err(loc.to_string(), format!("deal effect on '{k}' has no why"));
        }
    }
    for k in d.why.keys() {
        if !d.effects.contains_key(k) {
            err(
                loc.to_string(),
                format!("`why` for '{k}' but no effect on it"),
            );
        }
    }
}

/// `[bureau]`: publishes known meters, bends them by a sane amount, and
/// figures held back always come out again.
fn check_bureau(c: &Content, settable: &BTreeSet<&str>, err: &mut impl FnMut(String, String)) {
    use crate::bureau::{HELD, RELEASED};
    let Some(b) = &c.world.bureau else {
        return;
    };
    let mut err = |msg: String| err("world.bureau".into(), msg);
    if b.name.trim().is_empty() {
        err("needs a name".into());
    }
    if b.meters.is_empty() {
        err("needs at least one meter to publish".into());
    }
    let mut seen: BTreeSet<&str> = BTreeSet::new();
    for m in &b.meters {
        if known_meter(c, m).is_none() {
            err(format!("unknown meter '{m}'"));
        }
        if !seen.insert(m) {
            err(format!("publishes '{m}' twice"));
        }
    }
    if !(0..=20).contains(&b.tolerance) {
        err(format!("tolerance is {}; it must be 0..=20", b.tolerance));
    }
    if !(0..=30).contains(&b.captured_skew) {
        err(format!(
            "captured_skew is {}; it must be 0..=30",
            b.captured_skew
        ));
    }
    if settable.contains(HELD) && !settable.contains(RELEASED) {
        err(format!(
            "'{HELD}' is set but nothing sets '{RELEASED}', so the figures never come out"
        ));
    }
}

/// `[cabinet.leaks]`: sane chances, a reason for every cost, and pairs of
/// different ministers whose dilemmas exist, only come up after a leak and
/// carry a clue for each suspect.
fn check_leaks(
    c: &Content,
    settable: &BTreeSet<&str>,
    read: &BTreeSet<String>,
    err: &mut impl FnMut(String, String),
) {
    let l = &c.world.cabinet.leaks;
    let loc = || "world.cabinet.leaks".to_string();
    if l.overruled == 0 {
        if !l.pairs.is_empty() {
            err(
                loc(),
                "has pairs but overruled is 0, so nobody leaks".into(),
            );
        }
        return;
    }
    for (name, v) in [
        ("chance", l.chance),
        ("again_chance", l.again_chance),
        ("clue_accuracy", l.clue_accuracy),
    ] {
        if !(1..=100).contains(&v) {
            err(loc(), format!("{name} is {v}; it must be 1..=100"));
        }
    }
    if l.again_chance < l.chance {
        err(
            loc(),
            "again_chance must be at least chance: a leak let go makes the next likelier".into(),
        );
    }
    if l.cooldown == 0 {
        err(loc(), "cooldown must be at least 1".into());
    }
    if l.pairs.is_empty() {
        err(loc(), "needs at least one pair of suspects".into());
    }
    for (k, v) in &l.effects {
        if c.meter(k).is_none() {
            err(loc(), format!("effect on unknown meter '{k}'"));
        }
        if *v > 0 {
            err(loc(), format!("effect on '{k}' must not be positive"));
        }
        if l.why.get(k).is_none_or(|w| w.trim().is_empty()) {
            err(loc(), format!("effect on '{k}' has no why"));
        }
    }
    if !settable.contains(crate::leaks::TRAP_SPRUNG) {
        err(
            loc(),
            format!(
                "no option sets '{}', so nobody is ever caught",
                crate::leaks::TRAP_SPRUNG
            ),
        );
    }
    let mut seats: BTreeSet<&str> = BTreeSet::new();
    let hunts = l.pairs.iter().map(|p| p.dilemma.as_str());
    for id in hunts.chain([l.caught.as_str()]) {
        if !c.dilemma(id).is_some_and(|d| d.followup_only) {
            err(
                loc(),
                format!(
                    "dilemma '{id}' must exist and be followup_only, so it only follows a leak"
                ),
            );
        }
    }
    for p in &l.pairs {
        if p.text.trim().is_empty() {
            err(loc(), format!("the leak for '{}' has no text", p.dilemma));
        }
        for s in &p.suspects {
            if c.advisor(s).is_none() {
                err(loc(), format!("unknown minister '{s}'"));
            }
            if !seats.insert(s) {
                err(loc(), format!("'{s}' is a suspect twice"));
            }
            if !read.contains(&format!("leak_clue_{s}")) {
                err(
                    loc(),
                    format!("no callback reads 'leak_clue_{s}', so half the clues are missing"),
                );
            }
        }
    }
}

/// `[newsroom]`: papers that exist in `press.toml`, stories that need a
/// flag to exist and lead to real dilemmas, moves with known meters, and a
/// `why` for every effect.
fn check_newsroom(c: &Content, settable: &BTreeSet<&str>, err: &mut impl FnMut(String, String)) {
    let n = &c.world.newsroom;
    let fx_check = |loc: &str,
                    lists: &[&crate::content::Effects],
                    why: &crate::content::Reasons,
                    err: &mut dyn FnMut(String, String)| {
        for k in lists.iter().flat_map(|e| e.keys()) {
            if c.meter(k).is_none() {
                err(loc.to_string(), format!("unknown meter '{k}'"));
            } else if why.get(k).is_none_or(|w| w.trim().is_empty()) {
                err(loc.to_string(), format!("effect on '{k}' needs a why"));
            }
        }
    };
    if n.every > 0 && !(1..=100).contains(&n.max_chance) {
        err("newsroom".into(), "max_chance must be 1..=100".into());
    }
    if n.relation_limit < 0 || n.relation_weight < 0 {
        err(
            "newsroom".into(),
            "relation_limit and relation_weight can't be negative".into(),
        );
    }
    let mut ids = BTreeSet::new();
    for p in &n.paper {
        let loc = format!("newsroom paper '{}'", p.id);
        if !ids.insert(p.id.as_str()) {
            err(loc.clone(), "listed twice".into());
        }
        if !c.press.paper.iter().any(|q| q.id == p.id) {
            err(loc.clone(), "not a paper in press.toml".into());
        }
        if !(0..=100).contains(&p.appetite) {
            err(loc, "appetite must be 0..=100".into());
        }
    }
    let mut ids = BTreeSet::new();
    for st in &n.story {
        let loc = format!("newsroom story '{}'", st.id);
        if !is_ident(&st.id) || !ids.insert(st.id.as_str()) {
            err(loc.clone(), "ids must be unique and snake_case".into());
        }
        if st.requires.flags.is_empty() && st.requires.any_flags.is_empty() {
            err(
                loc.clone(),
                "needs a flag in requires: a story is about something you did".into(),
            );
        }
        if st.headline.trim().is_empty() || st.text.trim().is_empty() {
            err(loc.clone(), "needs a headline and text".into());
        }
        if !(0..=100).contains(&st.juice) {
            err(loc.clone(), "juice must be 0..=100".into());
        }
        if let Some(d) = &st.dilemma
            && c.dilemma(d).is_none()
        {
            err(loc.clone(), format!("unknown dilemma '{d}'"));
        }
        check_reqs(c, &st.requires, settable, &loc, err);
        fx_check(&loc, &[&st.effects], &st.why, err);
    }
    let mut ids = BTreeSet::new();
    for m in &n.moves {
        let loc = format!("newsroom move '{}'", m.id);
        if !is_ident(&m.id) || !ids.insert(m.id.as_str()) {
            err(loc.clone(), "ids must be unique and snake_case".into());
        }
        if m.label.trim().is_empty() || m.text.trim().is_empty() {
            err(loc.clone(), "needs a label and text".into());
        }
        if m.relation == 0 && m.rivals == 0 {
            err(loc.clone(), "changes no paper's goodwill".into());
        }
        fx_check(&loc, &[&m.effects, &m.if_left, &m.if_right], &m.why, err);
    }
}

/// `press.toml`: papers with unique ids and a side, a template for every
/// tone each paper can take, an article opening of two or more sentences
/// for every tone written for each paper's side, only known placeholders,
/// and option headline overrides that aren't blank or too long for a front
/// page. A `secret` option writes all three headlines, none of them naming
/// it, and every paper has a neutral `secret` opening that doesn't either.
fn check_press(c: &Content, err: &mut impl FnMut(String, String)) {
    use crate::press::{Side, Tone};
    const PLACEHOLDERS: [&str; 4] = ["{choice}", "{title}", "{leader}", "{country}"];
    const MAX_HEADLINE: usize = 110;
    const MAX_OPENING: usize = 320;
    let p = &c.press;
    let any_secret = c
        .dilemmas
        .iter()
        .any(|d| d.options.iter().any(|o| o.secret));
    let mut ids = BTreeSet::new();
    for paper in &p.paper {
        let loc = format!("press paper '{}'", paper.id);
        if !is_ident(&paper.id) || !ids.insert(paper.id.as_str()) {
            err(loc.clone(), "ids must be unique and snake_case".into());
        }
        if paper.name.trim().is_empty() {
            err(loc.clone(), "needs a name".into());
        }
        if paper.slant == 0 || paper.slant.abs() > 3 {
            err(loc.clone(), "slant must be -3..-1 or 1..3".into());
        }
        for tone in Tone::ALL {
            let ok = p
                .template
                .iter()
                .filter(|t| t.requires.is_empty())
                .any(|t| t.tone == tone && (t.side == Side::Any || t.side == paper.side()));
            if !ok {
                err(loc.clone(), format!("no {tone:?} template for its side"));
            }
            let has_opening = |side: Side| {
                p.opening
                    .iter()
                    .filter(|t| t.requires.is_empty())
                    .any(|t| !t.secret && t.tone == tone && t.side == side)
            };
            if !p.opening.is_empty() && !has_opening(paper.side()) {
                // Openings are written for one side, so rival papers never
                // print the same article on the same story.
                err(
                    loc.clone(),
                    format!("no {tone:?} opening written for its side"),
                );
            }
        }
        let has_secret = p
            .opening
            .iter()
            .filter(|t| t.requires.is_empty())
            .any(|t| t.secret && t.tone == Tone::Neutral && t.side == paper.side());
        if any_secret && !p.opening.is_empty() && !has_secret {
            err(
                loc.clone(),
                "no neutral secret opening written for its side".into(),
            );
        }
    }
    if !p.paper.is_empty() && p.press_step < 1 {
        err("press".into(), "press_step must be at least 1".into());
    }
    let templates = p.template.iter().map(|t| ("template", t));
    let openings = p.opening.iter().map(|t| ("opening", t));
    for (i, (kind, t)) in templates.chain(openings).enumerate() {
        let n = if kind == "template" {
            i + 1
        } else {
            i + 1 - p.template.len()
        };
        let loc = format!("press {kind} {n}");
        if t.text.trim().is_empty() {
            err(loc.clone(), "empty text".into());
        }
        if t.secret && (kind != "opening" || t.tone != Tone::Neutral) {
            err(loc.clone(), "only a neutral opening can be `secret`".into());
        }
        if t.secret && t.text.contains("{choice}") {
            err(loc.clone(), "a secret opening can't name {choice}".into());
        }
        if kind == "opening" {
            // An article's start: at least two sentences, short enough to
            // sit under a headline on the papers page.
            let sentences = t.text.matches(['.', '!', '?']).count();
            let chars = t.text.chars().count();
            if sentences < 2 || chars > MAX_OPENING {
                err(
                    loc.clone(),
                    format!(
                        "an opening needs two or more sentences in at most {MAX_OPENING} chars"
                    ),
                );
            }
        }
        let mut rest = t.text.as_str();
        while let Some(start) = rest.find('{') {
            let end = rest[start..].find('}').map(|e| start + e + 1);
            let tag = end.map(|e| &rest[start..e]).unwrap_or(&rest[start..]);
            let last = crate::inheritance::LAST_WORDS.contains(&tag);
            if !last && !PLACEHOLDERS.contains(&tag) {
                err(loc.clone(), format!("unknown placeholder '{tag}'"));
            }
            rest = &rest[end.unwrap_or(rest.len())..];
        }
    }
    for d in &c.dilemmas {
        for (i, o) in d.options.iter().enumerate() {
            let loc = format!("dilemma '{}' option {}", d.id, i + 1);
            let headlines = [&o.headline, &o.headline_left, &o.headline_right];
            if o.secret && headlines.iter().any(|h| h.is_none()) {
                err(
                    loc.clone(),
                    "a secret option needs `headline`, `headline_left` and `headline_right`: \
                     what the public can see"
                        .into(),
                );
            }
            let kept = d.keeps_secret(o);
            if kept && headlines.iter().any(|h| h.is_none()) {
                err(
                    loc.clone(),
                    "a secret briefing's option needs `headline`, `headline_left` and \
                     `headline_right`: what the public can see"
                        .into(),
                );
            }
            if !o.secret && !kept && o.headline.is_some() {
                err(
                    loc.clone(),
                    "`headline` is only for a secret option or a secret briefing's".into(),
                );
            }
            for h in headlines.into_iter().flatten() {
                let label = o.label.trim().trim_end_matches('.').to_lowercase();
                if o.secret && h.to_lowercase().contains(&label) {
                    err(
                        loc.clone(),
                        "a headline names the secret option it covers".into(),
                    );
                }
                let n = h.trim().chars().count();
                if n == 0 || n > MAX_HEADLINE {
                    err(
                        loc.clone(),
                        format!("a headline override must be 1..{MAX_HEADLINE} chars"),
                    );
                }
            }
        }
    }
}

/// `leader.toml`: every suggestion is a name the player could have typed,
/// no two alike; the first party is the one in `world.toml` and none is a
/// rival's; and every portrait has art.
fn check_leader(c: &Content, err: &mut impl FnMut(String, String)) {
    use crate::leader::{Leader, Pronouns};
    let l = &c.leader_choices;
    let lists = [
        ("names", &l.names),
        ("parties", &l.parties),
        ("portraits", &l.portraits),
    ];
    if lists.iter().all(|(_, v)| v.is_empty()) {
        return;
    }
    for (what, list) in lists {
        let loc = format!("leader {what}");
        if list.is_empty() {
            err(loc.clone(), "needs at least one".into());
        }
        let mut seen = BTreeSet::new();
        for s in list {
            if !seen.insert(s.to_lowercase()) {
                err(loc.clone(), format!("'{s}' is listed twice"));
            }
            let tidied = Leader {
                name: s.clone(),
                pronouns: Pronouns::They,
                age: 50,
                portrait: String::new(),
                party: s.clone(),
            }
            .tidy();
            let same = match what {
                "names" => tidied.name == *s,
                "parties" => tidied.party == *s,
                _ => is_ident(s),
            };
            if !same {
                err(
                    loc.clone(),
                    format!("'{s}' is too long or has odd characters"),
                );
            }
        }
    }
    let ours = &c.world.election.party;
    if c.leader.is_none() && l.parties.first().is_some_and(|p| p != ours) {
        err(
            "leader parties".into(),
            format!("the first must be '{ours}'"),
        );
    }
    for p in l.parties.iter().filter(|p| c.is_rival(p)) {
        err("leader parties".into(), format!("'{p}' is a rival's name"));
    }
    if let Some(root) = &c.root {
        for p in &l.portraits {
            if !root.join(format!("portraits/{p}.png")).is_file() {
                err("leader portraits".into(), format!("no art for '{p}'"));
            }
        }
    }
}

/// `voices.toml`: real factions, dilemmas and options, a name, job, place
/// and line for everyone, and (once there are any lines) a pool line for
/// every faction in every mood, so any decision can be heard in the street.
fn check_voices(c: &Content, err: &mut impl FnMut(String, String)) {
    use crate::voices::Mood;
    let lines = &c.voices.line;
    if lines.is_empty() {
        return;
    }
    for (i, l) in lines.iter().enumerate() {
        let loc = format!("voices line {} ({})", i + 1, l.name);
        if c.world.factions.iter().all(|f| f.id != l.faction) {
            err(loc.clone(), format!("unknown faction '{}'", l.faction));
        }
        if let Some(r) = &l.region
            && c.world.election.regions.iter().all(|x| x.id != *r)
        {
            err(loc.clone(), format!("unknown region '{r}'"));
        }
        for (field, v) in [
            ("name", &l.name),
            ("job", &l.job),
            ("place", &l.place),
            ("text", &l.text),
        ] {
            if v.trim().is_empty() {
                err(loc.clone(), format!("needs a {field}"));
            }
        }
        if l.text.chars().count() > 200 {
            err(
                loc.clone(),
                "text is over 200 chars; keep it to a quote".into(),
            );
        }
        match (&l.dilemma, &l.choice) {
            (None, Some(_)) => err(loc.clone(), "`choice` needs a `dilemma`".into()),
            (None, None) if l.mood.is_none() => err(loc.clone(), "pool lines need a mood".into()),
            (Some(d), choice) => match c.dilemma(d) {
                None => err(loc.clone(), format!("unknown dilemma '{d}'")),
                Some(dl) => {
                    if let Some(ch) = choice
                        && dl.options.iter().all(|o| o.key() != ch)
                    {
                        err(loc.clone(), format!("'{d}' has no option '{ch}'"));
                    }
                    if let Some(ch) = choice
                        && dl.options.iter().any(|o| o.key() == ch && o.secret)
                    {
                        err(
                            loc.clone(),
                            format!("'{ch}' is secret: the street can't have an opinion on it"),
                        );
                    }
                }
            },
            _ => {}
        }
    }
    for f in &c.world.factions {
        for m in Mood::ALL {
            let has = lines
                .iter()
                .filter(|l| l.requires.is_empty())
                .any(|l| l.dilemma.is_none() && l.faction == f.id && l.mood == Some(m));
            if !has {
                err(
                    "voices".into(),
                    format!("faction '{}' has no {m:?} line", f.id).to_lowercase(),
                );
            }
        }
    }
}

/// Starting scenarios: unique ids, overrides that name real meters and
/// ministers and stay in range, and flags some dilemma actually reads.
fn check_scenarios(
    c: &Content,
    read: &BTreeSet<String>,
    settable: &BTreeSet<String>,
    err: &mut impl FnMut(String, String),
) {
    let mut ids = BTreeSet::new();
    for sc in &c.scenarios {
        let loc = format!("scenario '{}'", sc.id);
        if !is_ident(&sc.id) {
            err(
                loc.clone(),
                "id must be lowercase letters, digits and _".into(),
            );
        }
        if !ids.insert(sc.id.as_str()) {
            err(loc.clone(), "duplicate scenario id".into());
        }
        if sc.name.trim().is_empty() || sc.description.trim().is_empty() {
            err(loc.clone(), "name and description are required".into());
        }
        if sc.intro.chars().count() > MAX_TEXT_CHARS {
            err(loc.clone(), format!("intro is over {MAX_TEXT_CHARS} chars"));
        }
        let changes_nothing = sc.start.is_empty()
            && sc.per_turn.is_empty()
            && sc.fail_below.is_empty()
            && sc.confidence.is_empty()
            && sc.flags.is_empty()
            && sc.term.is_none()
            && sc.opens_with.is_none();
        if changes_nothing && sc.difficulty != Difficulty::Normal {
            err(
                loc.clone(),
                format!(
                    "marked {} but overrides nothing",
                    sc.difficulty.label().to_lowercase()
                ),
            );
        }
        let maps = [
            ("start", &sc.start),
            ("per_turn", &sc.per_turn),
            ("fail_below", &sc.fail_below),
        ];
        for (field, map) in maps {
            for (id, v) in map {
                let Some(m) = known_meter(c, id) else {
                    err(loc.clone(), format!("{field}: unknown meter '{id}'"));
                    continue;
                };
                if field != "per_turn" && !(m.min..=m.max).contains(v) {
                    err(
                        loc.clone(),
                        format!("{field}.{id} = {v} is outside {}..={}", m.min, m.max),
                    );
                }
            }
        }
        for m in c.meters() {
            let start = sc.start.get(&m.id).copied().unwrap_or(m.start);
            let fail = sc.fail_below.get(&m.id).copied().or(m.fail_below);
            if let Some(fail) = fail.filter(|f| start <= *f) {
                err(
                    loc.clone(),
                    format!("{} starts at {start} but fails at or below {fail}", m.id),
                );
            }
        }
        for (id, v) in &sc.confidence {
            if c.advisor(id).is_none() {
                err(loc.clone(), format!("confidence: unknown minister '{id}'"));
            } else if !(0..=100).contains(v) {
                err(
                    loc.clone(),
                    format!("confidence.{id} = {v} is outside 0..=100"),
                );
            }
        }
        for f in &sc.flags {
            if !read.contains(f) {
                err(
                    loc.clone(),
                    format!("flag '{f}' is never read by any dilemma"),
                );
            }
        }
        if sc.term == Some(0) {
            err(loc.clone(), "term must be > 0".into());
        }
        let term = sc.term.unwrap_or(c.world.game.turns_per_term);
        let total = c.total_turns();
        if let Some(id) = &sc.opens_with {
            match c.dilemma(id) {
                None => err(loc.clone(), format!("opens_with: unknown dilemma '{id}'")),
                Some(d) if !d.followup_only || d.campaign || d.speech => err(
                    loc.clone(),
                    format!(
                        "opens_with: '{id}' must be followup_only, so other games never draw it"
                    ),
                ),
                Some(_) => {}
            }
        }
        let wants_seats = |t: &GoalTarget| t.seats.is_some();
        if let Some(g) = &sc.goal
            && (wants_seats(&g.target) || g.gold.as_ref().is_some_and(wants_seats))
            && sc.quarters.unwrap_or(total) < term
        {
            err(
                loc.clone(),
                "seats needs an election before the clock runs out".into(),
            );
        }
        if let Some(q) = sc.quarters {
            if !(1..=total).contains(&q) {
                err(
                    loc.clone(),
                    format!("quarters = {q} is outside 1..={total}"),
                );
            }
            if sc.goal.is_none() {
                err(
                    loc.clone(),
                    "quarters needs a [goal] to judge at the end".into(),
                );
            }
        }
        if let Some(g) = &sc.goal {
            check_target(c, &g.target, "goal", settable, &loc, err);
            if let Some(gold) = &g.gold {
                check_target(c, gold, "goal.gold", settable, &loc, err);
            }
        }
        check_unlock(c, sc, &loc, err);
    }
}

/// What extra content waits for is a win somebody can have.
fn check_key(
    c: &Content,
    key: &crate::unlocks::Key,
    loc: &str,
    err: &mut impl FnMut(String, String),
) {
    let id = &key.scenario;
    let problem = match c.scenario_def(id).map(|s| s.goal.as_ref()) {
        None => format!("unlock: unknown scenario '{id}'"),
        Some(None) => format!("unlock: '{id}' has no goal to beat"),
        Some(Some(g)) if key.at == UnlockAt::Gold && g.gold.is_none() => {
            format!("unlock: '{id}' has no [goal.gold]")
        }
        Some(Some(_)) => return,
    };
    err(loc.to_string(), problem);
}

/// A scenario's place on the ladder: the one it waits for exists, can be
/// beaten that well, and doesn't wait for this one in turn.
fn check_unlock(c: &Content, sc: &Scenario, loc: &str, err: &mut impl FnMut(String, String)) {
    let mut fail = |m: String| err(loc.to_string(), m);
    let Some(by) = &sc.unlocked_by else {
        if sc.unlock == UnlockAt::Gold {
            fail("unlock = \"gold\" needs unlocked_by".into());
        }
        return;
    };
    match c.scenario_def(by).map(|s| s.goal.as_ref()) {
        None => fail(format!("unlocked_by: unknown scenario '{by}'")),
        Some(None) => fail(format!("unlocked_by: '{by}' has no goal to beat")),
        Some(Some(g)) if sc.unlock == UnlockAt::Gold && g.gold.is_none() => {
            fail(format!("unlock = \"gold\", but '{by}' has no [goal.gold]"));
        }
        Some(Some(_)) => {}
    }
    // At most one step per scenario: longer than that is a cycle, reported
    // on every scenario that can never open because of it.
    let mut at = Some(by.as_str());
    for _ in 0..c.scenarios.len() {
        at = at
            .and_then(|id| c.scenario_def(id))
            .and_then(|s| s.unlocked_by.as_deref());
    }
    if at.is_some() {
        fail(format!("unlocked_by: '{by}' can never open: a cycle"));
    }
}

/// Longest goal summary: it opens the chronicle and sits in a tooltip.
/// The longest a handover note may be: three lines in the file.
const MAX_NOTE_CHARS: usize = 120;

/// The handover file (#446): every honesty band and agenda has at least one
/// right and one wrong note, notes are short and use known placeholders, and
/// each wrong note is a right one elsewhere, so its wording never gives it
/// away.
fn check_dossier(d: &crate::dossier::DossierConfig, err: &mut dyn FnMut(String)) {
    use crate::content::Agenda;
    use crate::dossier::{Band, Lines, PLACEHOLDERS};
    if !(0.0..=1.0).contains(&d.accuracy) {
        err(format!("accuracy {} must be 0 to 1", d.accuracy));
    }
    if !(0 < d.low_below && d.low_below <= d.high_from && d.high_from <= 100) {
        err("low_below and high_from must be in order within 1..=100".into());
    }
    if d.intro.trim().is_empty() || d.signed.trim().is_empty() {
        err("needs an intro and a signed line".into());
    }
    let honesty = Band::ALL.map(|b| (format!("honesty.{b:?}"), d.honesty.get(&b)));
    let agenda = [Agenda::Loyalist, Agenda::Careerist, Agenda::Plotter]
        .map(|a| (format!("agenda.{a:?}"), d.agenda.get(&a)));
    for group in [&honesty, &agenda] {
        for (key, lines) in group {
            let key = key.to_lowercase();
            let empty = Lines::default();
            let lines = lines.unwrap_or(&empty);
            for (kind, list) in [("right", &lines.right), ("wrong", &lines.wrong)] {
                if list.is_empty() {
                    err(format!("{key} needs at least one {kind} note"));
                }
                for note in list {
                    let n = note.chars().count();
                    if note.trim().is_empty() || n > MAX_NOTE_CHARS {
                        err(format!(
                            "{key}: \"{note}\" is {n} chars; notes are 1 to {MAX_NOTE_CHARS}"
                        ));
                    }
                    let rest = (PLACEHOLDERS.iter()).fold(note.clone(), |s, p| s.replace(p, ""));
                    if rest.contains(['{', '}']) {
                        err(format!(
                            "{key}: \"{note}\" has an unknown placeholder (known: {})",
                            PLACEHOLDERS.join(", ")
                        ));
                    }
                }
            }
            for note in &lines.wrong {
                if lines.right.contains(note) {
                    err(format!("{key}: \"{note}\" is both right and wrong"));
                }
                let elsewhere = (group.iter())
                    .filter_map(|(_, l)| *l)
                    .any(|l| l.right.contains(note));
                if !elsewhere {
                    err(format!(
                        "{key}: wrong note \"{note}\" is nobody's right note, so it gives itself away"
                    ));
                }
            }
        }
    }
}

const MAX_GOAL_CHARS: usize = 160;

/// A scenario's goal or gold target: a summary, at least one condition,
/// real meters with reachable bounds and flags something can set.
fn check_target(
    c: &Content,
    t: &GoalTarget,
    field: &str,
    settable: &BTreeSet<String>,
    loc: &str,
    err: &mut impl FnMut(String, String),
) {
    let mut fail = |m: String| err(loc.to_string(), format!("{field}: {m}"));
    let chars = t.summary.chars().count();
    if t.summary.trim().is_empty() {
        fail("summary is required".into());
    } else if chars > MAX_GOAL_CHARS {
        fail(format!(
            "summary is {chars} chars; keep it under {MAX_GOAL_CHARS}"
        ));
    }
    if t.meters.is_empty()
        && t.flags_all.is_empty()
        && t.max_resignations.is_none()
        && t.seats.is_none()
    {
        fail("sets no condition".into());
    }
    for (id, b) in &t.meters {
        let Some(m) = known_meter(c, id) else {
            fail(format!("unknown meter '{id}'"));
            continue;
        };
        if b.at_least.is_none() && b.at_most.is_none() {
            fail(format!("{id} needs at_least or at_most"));
        }
        for v in [b.at_least, b.at_most].into_iter().flatten() {
            if !(m.min..=m.max).contains(&v) {
                fail(format!("{id} = {v} is outside {}..={}", m.min, m.max));
            }
        }
        if let (Some(lo), Some(hi)) = (b.at_least, b.at_most)
            && lo > hi
        {
            fail(format!("{id} can't be at least {lo} and at most {hi}"));
        }
    }
    let most = c.world.cabinet.max_resignations;
    if let Some(n) = t.max_resignations.filter(|n| most > 0 && *n >= most) {
        fail(format!(
            "max_resignations = {n} always holds: {most} resignations end the game"
        ));
    }
    let house = c.world.election.seats;
    if let Some(n) = t.seats.filter(|n| !(1..=house).contains(n)) {
        fail(format!("seats = {n} is outside 1..={house}"));
    }
    for f in t.flags_all.iter().filter(|f| !settable.contains(*f)) {
        fail(format!("flag '{f}' is never set by anything"));
    }
}

/// A stat or faction: a meter the player knows about, unlike the hidden
/// trait records.
fn known_meter<'a>(c: &'a Content, id: &str) -> Option<&'a MeterDef> {
    c.meters().find(|m| m.id == id)
}

pub(crate) fn is_ident(s: &str) -> bool {
    !s.is_empty()
        && s.chars()
            .all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '_')
        && s.chars().next().is_some_and(|ch| ch.is_ascii_lowercase())
}
