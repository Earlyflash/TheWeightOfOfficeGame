//! The electorate as groups (docs/ELECTORATE.md): every cell of voter type
//! (a faction) × region × wealth band, each with its share of the voters
//! and a stance on five traits.
//!
//! A group approves of you as much as its type does, plus how well your
//! *record* on the traits matches what it wants. Records are hidden meters
//! that start at [`RECORD_START`], never drift, and are moved by effects
//! that name a trait. With every record there, a group's approval is exactly
//! its type's meter. What the rest of the game calls a faction's approval is
//! the share-weighted mean over that type's groups. A faction with no votes
//! (an institution, like the military) has no groups: its approval is its
//! meter, whatever your record.
//!
//! Groups come in content order (types, then regions, then bands) and
//! traits in [`TRAITS`] order, so every sum is deterministic.

use crate::content::{Content, Effects, MeterDef, MeterRef, PollBy, RegionDef, World};
use crate::game::Game;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The traits voters judge your record on: (id, name).
pub const TRAITS: [(&str, &str); 5] = [
    ("security", "Security"),
    ("fairness", "Fairness"),
    ("tradition", "Tradition"),
    ("prosperity", "Prosperity"),
    ("environment", "Environment"),
];

/// Where every record starts: the country has no opinion of you yet.
pub const RECORD_START: i32 = 50;

/// One number per trait, in [`TRAITS`] order.
pub type PerTrait<T> = [T; TRAITS.len()];

/// `[electorate]`: how records move approval, and the wealth bands.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields, default)]
pub struct ElectorateConfig {
    /// Approval points per record point, for a group that fully wants the
    /// trait (0 = records move nobody).
    pub k: f32,
    /// Wealth bands, poorest first. Empty = voters are not split by wealth.
    pub wealth: Vec<WealthBand>,
}

impl Default for ElectorateConfig {
    fn default() -> Self {
        Self {
            k: 0.3,
            wealth: Vec::new(),
        }
    }
}

/// `[[electorate.wealth]]`: a wealth band.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct WealthBand {
    pub id: String,
    pub name: String,
    /// trait -> what this band adds to its voters' stance (-1 to 1).
    #[serde(default)]
    pub stances: BTreeMap<String, f32>,
}

/// One cell of the electorate.
#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    /// The voter type: a faction's id.
    pub faction: String,
    /// `None` when the world has no regions.
    pub region: Option<String>,
    /// `None` when the world has no wealth bands.
    pub wealth: Option<String>,
    /// Share of the whole electorate, 0-1.
    pub share: f32,
    /// How much the group wants each trait: -1 (hates it) to 1 (wants it).
    pub stances: PerTrait<f32>,
}

impl Group {
    /// Who they are, in words: "Workers in the capital, low income".
    pub fn describe(&self, content: &Content) -> String {
        let mut out = (content.meter(&self.faction))
            .map_or(self.faction.as_str(), |f| f.name.as_str())
            .to_string();
        let region =
            (content.world.election.regions.iter()).find(|r| Some(&r.id) == self.region.as_ref());
        if let Some(r) = region {
            out += &format!(" in {}", r.within());
        }
        let band =
            (content.world.electorate.wealth.iter()).find(|b| Some(&b.id) == self.wealth.as_ref());
        if let Some(b) = band {
            out += &format!(", {}", b.name.to_lowercase());
        }
        out
    }

    /// The group's approval of you, when its type's meter reads `meter`.
    pub fn approval(&self, def: &MeterDef, meter: i32, records: &PerTrait<i32>, k: f32) -> f32 {
        let pull: f32 = self
            .stances
            .iter()
            .zip(records)
            .map(|(s, r)| s * (r - RECORD_START) as f32)
            .sum();
        (meter as f32 + pull * k).clamp(def.min as f32, def.max as f32)
    }
}

impl RegionDef {
    /// The region's name as it reads inside a sentence: "the capital".
    pub fn within(&self) -> String {
        match self.name.strip_prefix("The ") {
            Some(rest) => format!("the {rest}"),
            None => self.name.clone(),
        }
    }
}

/// The hidden record meters, in [`TRAITS`] order.
pub(crate) fn record_defs() -> Vec<MeterDef> {
    TRAITS
        .iter()
        .map(|(id, name)| MeterDef {
            id: id.to_string(),
            name: name.to_string(),
            start: RECORD_START,
            max: 100,
            drift_every: 1,
            ..Default::default()
        })
        .collect()
}

/// Every group with voters in it: types, then regions, then wealth bands,
/// in content order.
pub(crate) fn build_groups(world: &World) -> Vec<Group> {
    let total: f32 = world.factions.iter().map(|f| f.weight.max(0.0)).sum();
    let none = BTreeMap::new();
    let bands = &world.electorate.wealth;
    let mut out = Vec::new();
    for f in &world.factions {
        let places: Vec<_> = if world.election.regions.is_empty() {
            vec![(None, f.weight)]
        } else {
            (world.election.regions.iter())
                .map(|r| (Some(r), r.voters.get(&f.id).copied().unwrap_or(0.0)))
                .collect()
        };
        for (region, people) in places {
            // A region may split a type's voters its own way.
            let split = region
                .and_then(|r| r.wealth.get(&f.id))
                .unwrap_or(&f.wealth);
            let part = |id: &str| split.get(id).copied().unwrap_or(0.0).max(0.0);
            let whole: f32 = bands.iter().map(|b| part(&b.id)).sum();
            let cells: Vec<_> = if whole > 0.0 {
                bands
                    .iter()
                    .map(|b| (Some(b), part(&b.id) / whole))
                    .collect()
            } else {
                vec![(None, 1.0)]
            };
            for (band, part) in cells {
                let share = people.max(0.0) * part / total.max(1e-6);
                if share <= 0.0 {
                    continue;
                }
                let from = [
                    &f.stances,
                    region.map_or(&none, |r| &r.stances),
                    band.map_or(&none, |b| &b.stances),
                ];
                out.push(Group {
                    faction: f.id.clone(),
                    region: region.map(|r| r.id.clone()),
                    wealth: band.map(|b| b.id.clone()),
                    share,
                    stances: TRAITS.map(|(t, _)| {
                        let sum: f32 = from.iter().filter_map(|s| s.get(t)).sum();
                        sum.clamp(-1.0, 1.0)
                    }),
                });
            }
        }
    }
    out
}

/// The share-weighted mean of `of` over `faction`'s groups. `None` when it
/// has none.
fn mean(content: &Content, faction: &str, of: impl Fn(&Group) -> f32) -> Option<f32> {
    let (mut sum, mut share) = (0.0f32, 0.0f32);
    for g in content.groups().iter().filter(|g| g.faction == faction) {
        sum += g.share * of(g);
        share += g.share;
    }
    (share > 0.0).then_some(sum / share)
}

impl Content {
    /// How much a voter type approves of you: the mean over its groups, when
    /// its own meter reads `meter`.
    pub fn type_approval(&self, faction: &MeterDef, meter: i32, records: &PerTrait<i32>) -> f32 {
        // Nobody holds anything for or against you: exactly the meter, with
        // no rounding from the sum.
        if records.iter().all(|r| *r == RECORD_START) {
            return meter as f32;
        }
        let k = self.world.electorate.k;
        mean(self, &faction.id, |g| {
            g.approval(faction, meter, records, k)
        })
        .unwrap_or(meter as f32)
    }

    /// Every group's approval, in [`Content::groups`] order, when each type's
    /// meter reads `meter(type)`.
    pub fn group_approvals(
        &self,
        meter: impl Fn(&str) -> i32,
        records: &PerTrait<i32>,
    ) -> Vec<f32> {
        let k = self.world.electorate.k;
        self.groups()
            .iter()
            .map(|g| {
                let meter = meter(&g.faction);
                self.meter(&g.faction)
                    .map_or(meter as f32, |def| g.approval(def, meter, records, k))
            })
            .collect()
    }

    /// `effects` as they land on the meters the player knows: a change to a
    /// record becomes the approval it wins or loses with each voter type
    /// (before clamping); everything else is as written.
    pub fn landed<'a>(&'a self, effects: &'a Effects) -> Vec<(&'a str, f64)> {
        let mut out = Vec::with_capacity(effects.len());
        for (id, d) in effects {
            let Some(MeterRef::Record(t)) = self.meter_ref(id) else {
                out.push((id.as_str(), f64::from(*d)));
                continue;
            };
            for f in &self.world.factions {
                let pull = mean(self, &f.id, |g| g.stances[t]).unwrap_or(0.0);
                let shift = f64::from(pull * self.world.electorate.k) * f64::from(*d);
                if shift != 0.0 {
                    out.push((f.id.as_str(), shift));
                }
            }
        }
        out
    }

    /// The regions where `faction` moved most, most first, since your
    /// record stood at `before`: `way` is the way the whole type moved. Within a
    /// type only the record sets one region apart from another, so this is
    /// empty when the record hasn't moved.
    pub(crate) fn most_moved_regions(
        &self,
        faction: &str,
        before: &PerTrait<i32>,
        now: &PerTrait<i32>,
        way: i32,
    ) -> Vec<&str> {
        if now == before {
            return Vec::new();
        }
        let mut moved: Vec<(&str, f32)> = Vec::new();
        for r in &self.world.election.regions {
            let (mut sum, mut share) = (0.0f32, 0.0f32);
            for g in self.groups() {
                if g.faction == faction && g.region.as_ref() == Some(&r.id) {
                    let pull: f32 = (g.stances.iter().zip(now.iter().zip(before)))
                        .map(|(s, (n, b))| s * (n - b) as f32)
                        .sum();
                    sum += g.share * pull;
                    share += g.share;
                }
            }
            if share > 0.0 {
                moved.push((&r.id, way.signum() as f32 * sum / share));
            }
        }
        // Stable, so ties keep content order.
        moved.sort_by(|a, b| b.1.total_cmp(&a.1));
        moved.into_iter().map(|(id, _)| id).collect()
    }

    /// Why `meter` moved by `change` under `effects`: its own `why`, or, when
    /// only your record moved it, the `why` of the trait that did the most.
    pub(crate) fn reason(
        &self,
        meter: &str,
        change: i32,
        effects: &Effects,
        why: &BTreeMap<String, String>,
    ) -> String {
        if let Some(own) = why.get(meter) {
            return own.clone();
        }
        let mut best = (0.0, "");
        for (t, (id, _)) in TRAITS.iter().enumerate() {
            let Some(d) = effects.get(*id) else { continue };
            let pull = mean(self, meter, |g| g.stances[t]).unwrap_or(0.0);
            let shift = pull * (d * change.signum()) as f32;
            if shift > best.0 {
                best = (shift, id);
            }
        }
        why.get(best.1).cloned().unwrap_or_default()
    }
}

impl Game {
    /// Your record on each trait. A save from before records existed has
    /// none, which reads as [`RECORD_START`].
    pub fn records(&self) -> PerTrait<i32> {
        TRAITS.map(|(t, _)| self.state.records.get(t).copied().unwrap_or(RECORD_START))
    }

    /// A voter type's approval, unrounded.
    pub(crate) fn approval_of(&self, faction: &MeterDef, records: &PerTrait<i32>) -> f32 {
        let meter = self.state.values.get(&faction.id).copied().unwrap_or(0);
        self.content.type_approval(faction, meter, records)
    }

    /// Every group's approval of you now, in the order of
    /// [`Content::groups`].
    pub fn group_approvals(&self) -> Vec<f32> {
        let meter = |id: &str| self.state.values.get(id).copied().unwrap_or(0);
        self.content.group_approvals(meter, &self.records())
    }

    /// What the voters `who` picks out make of you on average, by their
    /// numbers. `None` when there are none.
    pub fn approval_among(&self, who: impl Fn(&Group) -> bool) -> Option<f32> {
        let approvals = self.group_approvals();
        let (mut sum, mut share) = (0.0f32, 0.0f32);
        for (g, a) in self.content.groups().iter().zip(approvals) {
            if who(g) {
                sum += g.share * a;
                share += g.share;
            }
        }
        (share > 0.0).then_some(sum / share)
    }

    /// Approval in each region or wealth band with voters in it, in content
    /// order. Empty for the nation, which isn't broken down.
    pub fn approval_by(&self, by: PollBy) -> Vec<(String, f32)> {
        let world = &self.content.world;
        let ids: Vec<&String> = match by {
            PollBy::Nation => Vec::new(),
            PollBy::Region => world.election.regions.iter().map(|r| &r.id).collect(),
            PollBy::Wealth => world.electorate.wealth.iter().map(|b| &b.id).collect(),
        };
        ids.into_iter()
            .filter_map(|id| {
                let here = |g: &Group| match by {
                    PollBy::Nation => false,
                    PollBy::Region => g.region.as_ref() == Some(id),
                    PollBy::Wealth => g.wealth.as_ref() == Some(id),
                };
                Some((id.clone(), self.approval_among(here)?))
            })
            .collect()
    }

    /// Every stat and voter type as the player's world sees it: the types'
    /// approval includes what their voters make of your record.
    pub fn meter_values(&self) -> BTreeMap<String, i32> {
        let mut values = self.state.values.clone();
        for f in &self.content.world.factions {
            values.insert(f.id.clone(), self.value(&f.id));
        }
        values
    }

    /// The meters `effects` would leave at or over their fail line, counting
    /// only those they move. Traits count through the types they sway.
    pub(crate) fn sunk_by(&self, effects: &Effects) -> Vec<&MeterDef> {
        let mut records = self.records();
        let mut swayed = false;
        for (r, (t, _)) in records.iter_mut().zip(TRAITS) {
            if let Some(d) = effects.get(t) {
                swayed = true;
                *r = (*r + d).clamp(0, 100);
            }
        }
        let content = &self.content;
        content
            .meters()
            .filter(|m| {
                let faction = matches!(content.meter_ref(&m.id), Some(MeterRef::Faction(_)));
                let delta = effects.get(&m.id).copied();
                if delta.is_none() && !(swayed && faction) {
                    return false;
                }
                let meter = self.state.values.get(&m.id).copied().unwrap_or(0);
                let meter = (meter + delta.unwrap_or(0)).clamp(m.min, m.max);
                let after = if faction {
                    content.type_approval(m, meter, &records).round() as i32
                } else {
                    meter
                };
                m.fail_below.is_some_and(|f| after <= f) || m.fail_above.is_some_and(|f| after >= f)
            })
            .collect()
    }
}

/// `[electorate]`, and the stances and wealth splits on types and regions.
pub(crate) fn check(c: &Content, err: &mut dyn FnMut(String, String)) {
    let cfg = &c.world.electorate;
    let bands = &cfg.wealth;
    if !(0.0..=1.0).contains(&cfg.k) {
        err(
            "world.electorate".into(),
            format!("k is {}; it must be 0..=1", cfg.k),
        );
    }
    let mut stances = |loc: &str, map: &BTreeMap<String, f32>| {
        for (t, v) in map {
            if !TRAITS.iter().any(|(id, _)| id == t) {
                err(loc.into(), format!("stance on unknown trait '{t}'"));
            }
            if !(-1.0..=1.0).contains(v) {
                err(
                    loc.into(),
                    format!("stance on '{t}' is {v}; it must be -1..=1"),
                );
            }
        }
    };
    for f in &c.world.factions {
        stances(&format!("faction '{}'", f.id), &f.stances);
    }
    for r in &c.world.election.regions {
        stances(&format!("region '{}'", r.id), &r.stances);
    }
    for b in bands {
        stances(&format!("wealth band '{}'", b.id), &b.stances);
    }
    for (i, b) in bands.iter().enumerate() {
        let loc = format!("wealth band '{}'", b.id);
        if !crate::validate::is_ident(&b.id) || bands[..i].iter().any(|x| x.id == b.id) {
            err(
                loc.clone(),
                "wealth band ids must be unique snake_case".into(),
            );
        }
        if b.name.trim().is_empty() {
            err(loc, "needs a name".into());
        }
    }
    let mut split = |loc: String, map: &BTreeMap<String, f32>| {
        for (b, v) in map {
            if !bands.iter().any(|x| x.id == *b) {
                err(loc.clone(), format!("unknown wealth band '{b}'"));
            }
            if !(0.0..=1.0).contains(v) {
                err(loc.clone(), format!("wealth.{b} is {v}; it must be 0..=1"));
            }
        }
        let sum: f32 = map.values().sum();
        if (sum - 1.0).abs() > 0.001 {
            err(
                loc,
                format!("its wealth split adds up to {sum}; it must be 1"),
            );
        }
    };
    for f in &c.world.factions {
        if f.votes() && (!bands.is_empty() || !f.wealth.is_empty()) {
            split(format!("faction '{}'", f.id), &f.wealth);
        }
    }
    for r in &c.world.election.regions {
        for (f, map) in &r.wealth {
            split(format!("region '{}', wealth of '{f}'", r.id), map);
        }
    }
    for r in &c.world.election.regions {
        for f in r.wealth.keys() {
            if r.voters.get(f).is_none_or(|v| *v <= 0.0) {
                err(
                    format!("region '{}'", r.id),
                    format!("splits '{f}' by wealth, but none of them live here"),
                );
            }
        }
    }
    for m in &c.world.stats {
        if !m.stances.is_empty() || !m.wealth.is_empty() {
            err(
                format!("stat '{}'", m.id),
                "stances and wealth are for factions only".into(),
            );
        }
    }
}
