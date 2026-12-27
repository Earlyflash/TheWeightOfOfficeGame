//! Elections: turn the voter groups' approval into votes, votes into seats,
//! and seats into a government. Pure functions over content; [`crate::Game`]
//! calls them with the live groups (and a national swing on election day).
//! Approvals are one number per group, in [`Content::groups`] order.
//!
//! The model, in four steps:
//! 1. **Your vote.** In each group (type x region x wealth band, see
//!    [`crate::electorate`]), `conversion` of the voters who approve of you
//!    actually vote for you. Your national share is the sum over groups by
//!    size, so 45% approval is roughly a 36% vote.
//! 2. **Opposition vote.** The rest of each group's voters split between the
//!    opposition parties by how strongly each draws them: its `appeal` to
//!    their type, plus its `appeal_traits` times what they want.
//! 3. **Seats.** D'Hondt over `seats`, among parties over `threshold`%.
//! 4. **Government.** You govern with a majority of seats, alone or with
//!    partners. A party will partner you when the voters it speaks for
//!    approve of you at least `partner_min` (weighted by its draw).

use crate::content::{Content, PartyDef};
use crate::electorate::{Group, TRAITS};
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
    /// How much the voters it speaks for approve of you (weighted by its
    /// draw, 0-100): what `partner_min` is compared with.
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

/// How strongly `party` draws the group's voters who don't vote for you.
fn draw(party: &PartyDef, group: &Group) -> f32 {
    let wants: f32 = TRAITS
        .iter()
        .zip(&group.stances)
        .filter_map(|((t, _), stance)| Some(party.appeal_traits.get(*t)? * stance))
        .sum();
    let appeal = party.appeal.get(&group.faction).copied().unwrap_or(0.0);
    (appeal.max(0.0) + wants).max(0.0)
}

/// A group's approval after a uniform `swing`, 0-100.
fn swung(approval: f32, swing: f32) -> f32 {
    (approval + swing).clamp(0.0, 100.0)
}

/// Each group's vote share for you, 0-100, after a uniform `swing`.
pub fn your_votes(content: &Content, approval: &[f32], swing: f32) -> Vec<f32> {
    let conversion = content.world.election.conversion.clamp(0.0, 1.0);
    let vote = |a: &f32| swung(*a, swing) * conversion;
    approval.iter().map(vote).collect()
}

/// How one group votes.
struct GroupVote<'a> {
    group: &'a Group,
    /// Vote share 0-100 per party, yours first.
    votes: Vec<f32>,
}

/// How each group votes. [`count`] and [`regions`] both add these up.
fn group_votes<'a>(content: &'a Content, approval: &[f32], swing: f32) -> Vec<GroupVote<'a>> {
    let parties = &content.world.election.parties;
    content
        .groups()
        .iter()
        .zip(your_votes(content, approval, swing))
        .map(|(group, mine)| {
            let rest = 100.0 - mine;
            let draws: Vec<f32> = parties.iter().map(|p| draw(p, group)).collect();
            let sum: f32 = draws.iter().sum();
            let mut votes = vec![mine];
            if sum > 0.0 {
                votes.extend(draws.iter().map(|d| rest * (d / sum)));
            } else {
                // Nobody speaks for them: an even split.
                let n = parties.len().max(1);
                votes.extend(std::iter::repeat_n(rest / n as f32, n));
            }
            GroupVote { group, votes }
        })
        .collect()
}

/// What low approval cost you: vote share (points) by whatever `key` picks
/// out of a group, against every group approving at 50. Below zero where
/// they do better than that. `votes` are [`your_votes`].
pub fn shortfall<'a>(
    content: &'a Content,
    votes: &[f32],
    key: impl Fn(&'a Group) -> Option<&'a str>,
) -> BTreeMap<&'a str, f32> {
    let par = 50.0 * content.world.election.conversion.clamp(0.0, 1.0);
    let mut out = BTreeMap::new();
    for (g, v) in content.groups().iter().zip(votes) {
        if let Some(k) = key(g) {
            *out.entry(k).or_default() += g.share * (par - v);
        }
    }
    out
}

/// How much `party`'s voters approve of you: every type it draws, by how
/// strongly, averaged over the type's groups.
fn mood(content: &Content, party: &PartyDef, approval: &[f32], swing: f32) -> f32 {
    let mut size: BTreeMap<&str, f32> = BTreeMap::new();
    for g in content.groups() {
        *size.entry(&g.faction).or_default() += g.share;
    }
    let (mut sum, mut weight) = (0.0f32, 0.0f32);
    for (g, a) in content.groups().iter().zip(approval) {
        let w = draw(party, g) * g.share / size[g.faction.as_str()];
        sum += w * swung(*a, swing);
        weight += w;
    }
    if weight > 0.0 { sum / weight } else { 0.0 }
}

/// Count an election from the groups' approvals (0-100, in
/// [`Content::groups`] order), after a uniform national `swing` in approval
/// points.
pub fn count(content: &Content, approval: &[f32], swing: f32) -> Count {
    let cfg = &content.world.election;

    let mut votes = vec![0.0f32; cfg.parties.len().max(1) + 1];
    for g in group_votes(content, approval, swing) {
        for (total, v) in votes.iter_mut().zip(&g.votes) {
            *total += g.group.share * v;
        }
    }
    let (you, opp) = (votes[0], &votes[1..]);
    let mine = your_votes(content, approval, swing);
    let mut costliest: Vec<(String, f32)> = shortfall(content, &mine, |g| Some(&g.faction))
        .into_iter()
        // Rounding in the sum is no reason to name anyone.
        .filter(|(_, pts)| *pts > 1e-3)
        .map(|(id, pts)| (id.to_string(), pts))
        .collect();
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
        for (p, v) in cfg.parties.iter().zip(opp) {
            let mood = mood(content, p, approval, swing);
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
pub fn regions(content: &Content, approval: &[f32], swing: f32) -> Vec<RegionResult> {
    let cfg = &content.world.election;
    let groups = group_votes(content, approval, swing);
    cfg.regions
        .iter()
        .map(|r| {
            let here =
                || (groups.iter()).filter(|g| g.group.region.as_deref() == Some(r.id.as_str()));
            let people: f32 = here().map(|g| g.group.share).sum();
            let mut votes = vec![0.0f32; cfg.parties.len().max(1) + 1];
            for g in here() {
                for (total, v) in votes.iter_mut().zip(&g.votes) {
                    *total += g.group.share / people * v;
                }
            }
            RegionResult {
                id: r.id.clone(),
                size: 100.0 * people,
                votes,
            }
        })
        .collect()
}

/// A voter group whose vote for you moved between two elections.
#[derive(Debug, Clone, PartialEq)]
pub struct Shift<'a> {
    pub group: &'a Group,
    /// How much more (or less) of the group voted for you, in points of its
    /// own vote.
    pub points: f32,
}

/// The two groups whose vote for you moved the national result most from
/// `before` to `after` (both [`your_votes`]), biggest first. The second is
/// of another type: neighbours of one type mostly move together, and naming
/// both says nothing new. Moves under half a point don't count.
pub fn moved_most<'a>(content: &'a Content, before: &[f32], after: &[f32]) -> Vec<Shift<'a>> {
    let groups = content.groups();
    // Not from this electorate: a save from before groups voted.
    if before.len() != groups.len() || after.len() != groups.len() {
        return Vec::new();
    }
    let mut all: Vec<Shift> = groups
        .iter()
        .zip(before.iter().zip(after))
        .map(|(group, (b, a))| Shift {
            group,
            points: a - b,
        })
        .filter(|s| s.points.abs() >= 0.5)
        .collect();
    // Stable, so ties stay in content order.
    let weight = |s: &Shift| s.group.share * s.points.abs();
    all.sort_by(|a, b| weight(b).total_cmp(&weight(a)));
    let Some(first) = all.first().cloned() else {
        return Vec::new();
    };
    let second = (all.into_iter()).find(|s| s.group.faction != first.group.faction);
    std::iter::once(first).chain(second).collect()
}
