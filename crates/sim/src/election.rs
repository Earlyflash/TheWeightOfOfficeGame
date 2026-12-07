//! Elections: turn faction approval into votes, votes into seats, and seats
//! into a government. Pure functions over content; [`crate::Game`] calls
//! them with the live meters (and a national swing on election day).
//!
//! The model, in four steps:
//! 1. **Your vote.** In each faction, `conversion` of the voters who approve
//!    of you actually vote for you. Your national share is the
//!    faction-weighted sum, so 45% approval is roughly a 36% vote.
//! 2. **Opposition vote.** The rest of each faction's voters split between
//!    the opposition parties by their `appeal` to that faction.
//! 3. **Seats.** D'Hondt over `seats`, among parties over `threshold`%.
//! 4. **Government.** You govern with a majority of seats, alone or with
//!    partners. A party will partner you when the factions it speaks for
//!    approve of you at least `partner_min` (appeal-weighted).

use crate::content::Content;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Id used for the player's own party in results.
pub const YOUR_PARTY: &str = "government";

/// One party's showing in an election.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PartyResult {
    pub id: String,
    pub name: String,
    /// Share of the national vote, 0-100.
    pub votes: f32,
    pub seats: u32,
    /// Its voters approve of you enough for it to join your government.
    pub willing: bool,
    /// How much the factions it speaks for approve of you (appeal-weighted,
    /// 0-100): what `partner_min` is compared with.
    #[serde(default)]
    pub mood: f32,
}

/// What an election (or a projection of one) produced.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Count {
    /// Your party first, then the opposition in content order.
    pub parties: Vec<PartyResult>,
    pub total_seats: u32,
    /// Seats needed to govern: more than half.
    pub majority: u32,
    /// Ids of the parties you would govern with (empty = alone or not at all).
    pub coalition: Vec<String>,
    pub won: bool,
    /// Up to two factions whose low approval cost you most, with the vote
    /// share (points) each would have added at 50 approval.
    pub costliest: Vec<(String, f32)>,
}

impl Count {
    pub fn yours(&self) -> &PartyResult {
        &self.parties[0]
    }

    /// Your seats plus your partners' seats.
    pub fn coalition_seats(&self) -> u32 {
        self.yours().seats
            + self
                .parties
                .iter()
                .filter(|p| self.coalition.contains(&p.id))
                .map(|p| p.seats)
                .sum::<u32>()
    }

    /// Plain-language account of the result: what happened and why.
    pub fn explain(&self, content: &Content) -> Vec<String> {
        let mut out = Vec::new();
        let you = self.yours();
        let mut ranked: Vec<&PartyResult> = self.parties.iter().collect();
        ranked.sort_by(|a, b| b.seats.cmp(&a.seats).then(b.votes.total_cmp(&a.votes)));
        let place = ranked.iter().position(|p| p.id == you.id).unwrap_or(0);
        let place = match place {
            0 => "the largest party".to_string(),
            1 => format!("second, behind {}", ranked[0].name),
            _ => format!("in third place or lower, behind {}", ranked[0].name),
        };
        out.push(format!(
            "{} won {:.1}% of the vote and {} of {} seats: {place}. {} seats are needed to govern.",
            you.name, you.votes, you.seats, self.total_seats, self.majority
        ));
        let names = |ids: &[String]| -> String {
            let n: Vec<&str> = ids
                .iter()
                .filter_map(|id| self.parties.iter().find(|p| &p.id == id))
                .map(|p| p.name.as_str())
                .collect();
            n.join(" and ")
        };
        if self.won && self.coalition.is_empty() {
            out.push("You can govern alone.".into());
        } else if self.won {
            out.push(format!(
                "With {} you command {} seats and form a government.",
                names(&self.coalition),
                self.coalition_seats()
            ));
        } else {
            let willing: Vec<String> = self
                .parties
                .iter()
                .skip(1)
                .filter(|p| p.willing)
                .map(|p| p.id.clone())
                .collect();
            let reach = you.seats
                + self
                    .parties
                    .iter()
                    .skip(1)
                    .filter(|p| p.willing)
                    .map(|p| p.seats)
                    .sum::<u32>();
            if willing.is_empty() {
                out.push(format!(
                    "No party would join you: their voters no longer trust you. You are {} seats short.",
                    self.majority.saturating_sub(you.seats)
                ));
            } else {
                out.push(format!(
                    "Even with {} you reach only {reach} seats.",
                    names(&willing)
                ));
            }
        }
        if !self.costliest.is_empty() {
            let parts: Vec<String> = self
                .costliest
                .iter()
                .map(|(id, pts)| {
                    let name = content.meter(id).map(|m| m.name.as_str()).unwrap_or(id);
                    format!("{name} ({pts:.1} points)")
                })
                .collect();
            out.push(format!("Cost you most: {}.", parts.join(", ")));
        }
        out
    }
}

/// How one faction votes.
struct FactionVote {
    id: String,
    /// Share of the electorate, 0-1.
    share: f32,
    /// Its vote share for you, 0-100.
    mine: f32,
    /// How the rest split between the opposition parties (content order),
    /// as fractions adding up to 1.
    parts: Vec<f32>,
}

impl FactionVote {
    /// Vote share 0-100 per party, yours first.
    fn votes(&self) -> impl Iterator<Item = f32> + '_ {
        let rest = 100.0 - self.mine;
        std::iter::once(self.mine).chain(self.parts.iter().map(move |p| rest * p))
    }
}

/// How each faction votes. [`count`] and [`regions`] both add these up.
fn faction_votes(
    content: &Content,
    approval: &BTreeMap<String, f32>,
    swing: f32,
) -> Vec<FactionVote> {
    let world = &content.world;
    let cfg = &world.election;
    let total_w: f32 = world
        .factions
        .iter()
        .map(|f| f.weight)
        .sum::<f32>()
        .max(1e-6);
    let conversion = cfg.conversion.clamp(0.0, 1.0);
    let at = |id: &str| (approval.get(id).copied().unwrap_or(50.0) + swing).clamp(0.0, 100.0);
    world
        .factions
        .iter()
        .map(|f| {
            let mine = at(&f.id) * conversion;
            let appeal: Vec<f32> = if cfg.parties.is_empty() {
                vec![1.0]
            } else {
                cfg.parties
                    .iter()
                    .map(|p| p.appeal.get(&f.id).copied().unwrap_or(0.0).max(0.0))
                    .collect()
            };
            let sum: f32 = appeal.iter().sum();
            let parts = appeal
                .iter()
                .map(|w| {
                    if sum > 0.0 {
                        w / sum
                    } else {
                        1.0 / appeal.len() as f32
                    }
                })
                .collect();
            FactionVote {
                id: f.id.clone(),
                share: f.weight / total_w,
                mine,
                parts,
            }
        })
        .collect()
}

/// Count an election from faction approvals (faction id -> 0-100), after a
/// uniform national `swing` in approval points.
pub fn count(content: &Content, approval: &BTreeMap<String, f32>, swing: f32) -> Count {
    let world = &content.world;
    let cfg = &world.election;
    let conversion = cfg.conversion.clamp(0.0, 1.0);
    let at = |id: &str| (approval.get(id).copied().unwrap_or(50.0) + swing).clamp(0.0, 100.0);

    let mut you = 0.0f32;
    let mut opp: Vec<f32> = vec![0.0; cfg.parties.len().max(1)];
    let mut costliest = Vec::new();
    for f in faction_votes(content, approval, swing) {
        let (share, a) = (f.share, at(&f.id));
        you += share * f.mine;
        if a < 50.0 && share > 0.0 {
            costliest.push((f.id.clone(), share * (50.0 - a) * conversion));
        }
        let rest = 100.0 - f.mine;
        for (o, part) in opp.iter_mut().zip(&f.parts) {
            *o += share * rest * part;
        }
    }
    costliest.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    costliest.truncate(2);

    let mut parties = vec![PartyResult {
        id: YOUR_PARTY.into(),
        name: cfg.party.clone(),
        votes: you,
        seats: 0,
        willing: false,
        mood: 0.0,
    }];
    if cfg.parties.is_empty() {
        parties.push(PartyResult {
            id: "opposition".into(),
            name: "The opposition".into(),
            votes: opp[0],
            seats: 0,
            willing: false,
            mood: 0.0,
        });
    } else {
        for (p, v) in cfg.parties.iter().zip(&opp) {
            let w: f32 = p.appeal.values().map(|x| x.max(0.0)).sum();
            let mood = if w > 0.0 {
                p.appeal
                    .iter()
                    .map(|(id, x)| x.max(0.0) * at(id))
                    .sum::<f32>()
                    / w
            } else {
                0.0
            };
            parties.push(PartyResult {
                id: p.id.clone(),
                name: p.name.clone(),
                votes: *v,
                seats: 0,
                willing: p.partner_min.is_some_and(|m| mood >= m),
                mood,
            });
        }
    }

    // D'Hondt. Ties go to the earlier party (yours first), deterministically.
    let total_seats = cfg.seats.max(1);
    let eligible: Vec<bool> = parties.iter().map(|p| p.votes >= cfg.threshold).collect();
    for _ in 0..total_seats {
        let mut best: Option<(usize, f32)> = None;
        for (i, p) in parties.iter().enumerate() {
            if !eligible[i] {
                continue;
            }
            let q = p.votes / (p.seats + 1) as f32;
            if best.is_none_or(|(_, b)| q > b) {
                best = Some((i, q));
            }
        }
        match best {
            Some((i, _)) => parties[i].seats += 1,
            None => break,
        }
    }

    // Government: you, then the biggest willing partners until a majority.
    let majority = total_seats / 2 + 1;
    let mut seats = parties[0].seats;
    let mut partners: Vec<&PartyResult> = parties.iter().skip(1).filter(|p| p.willing).collect();
    partners.sort_by_key(|p| std::cmp::Reverse(p.seats));
    let mut coalition = Vec::new();
    for p in partners {
        if seats >= majority {
            break;
        }
        seats += p.seats;
        coalition.push(p.id.clone());
    }
    let won = seats >= majority;
    if !won {
        coalition.clear();
    }
    Count {
        parties,
        total_seats,
        majority,
        coalition,
        won,
        costliest,
    }
}

/// One region's result on election night.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RegionResult {
    pub id: String,
    /// Share of the national electorate living here, 0-100.
    pub size: f32,
    /// Vote share 0-100 per party, in the same order as [`Count::parties`].
    pub votes: Vec<f32>,
}

impl RegionResult {
    /// Index (into [`Count::parties`]) of the party that carried the region.
    /// Ties go to the earlier party, so yours first.
    pub fn winner(&self) -> usize {
        let mut best = 0;
        for (i, v) in self.votes.iter().enumerate() {
            if *v > self.votes[best] {
                best = i;
            }
        }
        best
    }
}

/// Every region's result, in content order, from the same approvals and
/// swing as [`count`]. The regions add up to the national vote: summing
/// `size * votes / 100` over regions gives each party's national share.
pub fn regions(
    content: &Content,
    approval: &BTreeMap<String, f32>,
    swing: f32,
) -> Vec<RegionResult> {
    let world = &content.world;
    let total_w: f32 = world
        .factions
        .iter()
        .map(|f| f.weight)
        .sum::<f32>()
        .max(1e-6);
    let fv = faction_votes(content, approval, swing);
    let n = fv.first().map_or(0, |f| f.parts.len() + 1);
    world
        .election
        .regions
        .iter()
        .map(|r| {
            let people: f32 = r.voters.values().map(|v| v.max(0.0)).sum();
            let mut votes = vec![0.0f32; n];
            for f in &fv {
                let here = r.voters.get(&f.id).copied().unwrap_or(0.0).max(0.0);
                if people > 0.0 {
                    for (v, x) in votes.iter_mut().zip(f.votes()) {
                        *v += here / people * x;
                    }
                }
            }
            RegionResult {
                id: r.id.clone(),
                size: 100.0 * people / total_w,
                votes,
            }
        })
        .collect()
}
