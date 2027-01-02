//! Voices from the street: after each decision, two or three ordinary
//! people from the factions it moved most say what they make of it, so a
//! choice lands on people rather than on a bar ("Workers −4").
//!
//! Lines live in `content/voices.toml`: a pool per faction and mood, plus
//! optional lines for one dilemma (or one option of it) that take the
//! pool's place. Lines take turns in an order drawn from the game's seed
//! (see [`crate::rotation`]), so nobody repeats themselves until their pool
//! runs out. Of those whose turn it is, whoever lives where the faction moved
//! most goes first (see [`crate::electorate`]). Picking never touches the game's random stream, and the same
//! game always hears the same voices.

use crate::content::{Content, Requirements};
use crate::electorate::{RECORD_START, TRAITS};
use crate::game::{Game, TurnReport};
use crate::rotation::Aired;
use serde::{Deserialize, Serialize};

/// Most voices shown after one decision.
pub const MAX_VOICES: usize = 3;
/// A fall this big (or bigger) makes a faction angry rather than worried.
pub const ANGRY_AT: i32 = -4;

/// How a faction took the decision.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mood {
    Pleased,
    Worried,
    Angry,
}

impl Mood {
    pub const ALL: [Mood; 3] = [Mood::Pleased, Mood::Worried, Mood::Angry];

    /// The mood a change in a faction's approval puts it in.
    pub fn of(delta: i32) -> Mood {
        if delta > 0 {
            Mood::Pleased
        } else if delta <= ANGRY_AT {
            Mood::Angry
        } else {
            Mood::Worried
        }
    }
}

/// One person and what they said.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Line {
    /// The faction they belong to.
    pub faction: String,
    /// Pool lines need a mood; a dilemma line without one fits any mood.
    #[serde(default)]
    pub mood: Option<Mood>,
    /// Ties the line to one dilemma, where it replaces the pool.
    #[serde(default)]
    pub dilemma: Option<String>,
    /// With `dilemma`: only after this option (its label).
    #[serde(default)]
    pub choice: Option<String>,
    /// First name, e.g. "Mara".
    pub name: String,
    /// Their job, e.g. "docker".
    pub job: String,
    /// Where they live, e.g. "Selm".
    pub place: String,
    /// The region (`[[election.regions]]`) that place is in. Of the lines
    /// whose turn it is, one from where the faction moved most speaks first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub region: Option<String>,
    /// Said only while this holds, e.g. about a last leader (`inherited_`
    /// flags, see [`crate::inheritance`]).
    #[serde(default, skip_serializing_if = "Requirements::is_empty")]
    pub requires: Requirements,
    /// What they said, without quotation marks.
    pub text: String,
}

impl Line {
    /// Who is speaking, as a paper would put it: "Mara, a docker in Selm".
    pub fn who(&self) -> String {
        let job = self.job.to_lowercase();
        let hard_u = ["uni", "use"].iter().any(|u| job.starts_with(u));
        let article = if job.starts_with(['a', 'e', 'i', 'o', 'u']) && !hard_u {
            "an"
        } else {
            "a"
        };
        let at = if self.place.ends_with("border") {
            "on"
        } else {
            "in"
        };
        format!("{}, {article} {} {at} {}", self.name, self.job, self.place)
    }
}

/// `voices.toml`.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Voices {
    #[serde(default)]
    pub line: Vec<Line>,
}

/// A voice as a [`TurnReport`] keeps it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct Heard {
    pub faction: String,
    /// How far the faction moved.
    pub delta: i32,
    /// Index into [`Voices::line`].
    pub line: usize,
}

/// A voice picked for a report.
#[derive(Debug, Clone, PartialEq)]
pub struct StreetVoice<'a> {
    /// The faction's id.
    pub faction: &'a str,
    pub mood: Mood,
    /// How far the faction moved.
    pub delta: i32,
    pub line: &'a Line,
}

impl Game {
    /// The people this turn's report quotes, biggest move first (falls
    /// before rises on a tie).
    pub fn street_voices(&self, r: &TurnReport) -> Vec<StreetVoice<'_>> {
        r.voices
            .iter()
            .filter_map(|h| {
                Some(StreetVoice {
                    faction: self.content.meter(&h.faction)?.id.as_str(),
                    mood: Mood::of(h.delta),
                    delta: h.delta,
                    line: self.content.voices.line.get(h.line)?,
                })
            })
            .collect()
    }

    /// Ask the street about a finished turn: up to [`MAX_VOICES`] people
    /// from the factions it moved most go into `r`, with any clues to what
    /// comes next.
    pub(crate) fn hear_street(&mut self, r: &mut TurnReport) {
        self.report_clues(r);
        let decision = if r.deferred {
            None
        } else {
            // Not one a minister took on the same evening.
            let mine = self.state.history.iter().rev().find(|o| o.by.is_none());
            mine.map(|o| (o.dilemma.clone(), o.key().to_string()))
        };
        let (content, now) = (std::sync::Arc::clone(&self.content), self.records());
        let mut moved: Vec<(usize, &str, i32)> = content
            .world
            .factions
            .iter()
            .enumerate()
            .filter_map(|(i, f)| {
                let d = r.changes.get(&f.id).copied().unwrap_or(0);
                (d != 0).then_some((i, f.id.as_str(), d))
            })
            .collect();
        moved.sort_by_key(|&(i, _, d)| (std::cmp::Reverse(d.abs()), d, i));
        moved.truncate(MAX_VOICES);
        let since = TRAITS.map(|(t, _)| {
            let before = self.state.street_records.get(t);
            before.copied().unwrap_or(RECORD_START)
        });
        let speakers: Vec<(&str, i32, Vec<&str>)> = moved
            .into_iter()
            .map(|(_, f, delta)| (f, delta, content.most_moved_regions(f, &since, &now, delta)))
            .collect();
        r.voices = speakers
            .into_iter()
            .filter_map(|(faction, delta, regions)| {
                let decision = decision.as_ref().map(|(d, c)| (d.as_str(), c.as_str()));
                let mut lines = candidates(&content, decision, faction, Mood::of(delta));
                lines.retain(|&i| self.meets(&content.voices.line[i].requires));
                let line = speaker(
                    &content,
                    &lines,
                    &regions,
                    self.state.seed,
                    &self.state.street_heard,
                    &mut self.state.aired,
                )?;
                self.state.street_heard.push(line);
                Some(Heard {
                    faction: faction.to_string(),
                    delta,
                    line,
                })
            })
            .collect();
        self.state.street_records.clone_from(&self.state.records);
    }
}

/// The lines (by index) `faction` may say in `mood`: the decision's own lines
/// if it has any for this faction (an option's lines before the dilemma's),
/// else the pool.
fn candidates(
    content: &Content,
    decision: Option<(&str, &str)>,
    faction: &str,
    mood: Mood,
) -> Vec<usize> {
    let lines = |tied: &dyn Fn(&Line) -> bool| -> Vec<usize> {
        content
            .voices
            .line
            .iter()
            .enumerate()
            .filter(|(_, l)| l.faction == faction && l.mood.is_none_or(|m| m == mood) && tied(l))
            .map(|(i, _)| i)
            .collect()
    };
    let mut candidates = Vec::new();
    if let Some((dilemma, choice)) = decision {
        let own = |l: &Line| l.dilemma.as_deref() == Some(dilemma);
        candidates = lines(&|l| own(l) && l.choice.as_deref() == Some(choice));
        if candidates.is_empty() {
            candidates = lines(&|l| own(l) && l.choice.is_none());
        }
    }
    if candidates.is_empty() {
        candidates = lines(&|l| l.dilemma.is_none());
    }
    candidates
}

/// Who of `lines` speaks: of those least heard so far, one from the earliest
/// of `regions`, unless they were among the last half of `lines` to be
/// `heard`.
fn speaker(
    content: &Content,
    lines: &[usize],
    regions: &[&str],
    seed: u64,
    heard: &[usize],
    aired: &mut Aired,
) -> Option<usize> {
    let recent: Vec<usize> = (heard.iter().rev().filter(|i| lines.contains(i)))
        .take(lines.len() / 2)
        .copied()
        .collect();
    aired.next_by(seed, "voice", lines, &recent, |i| {
        let home = content.voices.line[i].region.as_deref();
        (regions.iter().position(|r| Some(*r) == home)).unwrap_or(regions.len())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use std::path::Path;
    use std::sync::Arc;

    fn content() -> Arc<Content> {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
        Arc::new(Content::load_dir(dir).expect("content loads"))
    }

    #[test]
    fn moods_follow_the_size_of_the_move() {
        assert_eq!(Mood::of(3), Mood::Pleased);
        assert_eq!(Mood::of(-1), Mood::Worried);
        assert_eq!(Mood::of(ANGRY_AT), Mood::Angry);
    }

    #[test]
    fn voices_come_from_the_factions_that_moved_most_and_repeat_exactly() {
        let content = content();
        let mut seen_any = false;
        for seed in 0..20 {
            let mut a = Game::new(content.clone(), seed);
            let mut b = Game::new(content.clone(), seed);
            for _ in 0..6 {
                if a.is_over() {
                    break;
                }
                let ra = a.choose(0).expect("choice");
                let rb = b.choose(0).expect("choice");
                let va = a.street_voices(&ra);
                let vb = b.street_voices(&rb);
                assert_eq!(va, vb, "same seed, same voices");
                assert!(va.len() <= MAX_VOICES);
                for w in va.windows(2) {
                    assert!(w[0].delta.abs() >= w[1].delta.abs(), "biggest move first");
                }
                for v in &va {
                    assert_eq!(v.line.faction, v.faction);
                    assert_eq!(v.mood, Mood::of(v.delta));
                    assert_eq!(ra.changes.get(v.faction).copied(), Some(v.delta));
                    seen_any = true;
                }
            }
        }
        assert!(seen_any, "some decision should move a faction");
    }

    #[test]
    fn street_lines_take_turns_and_never_come_back_soon() {
        let content = content();
        let lines = &content.voices.line;
        for seed in 0..60 {
            let mut g = Game::new(content.clone(), seed);
            let mut heard: BTreeMap<(String, Mood), Vec<usize>> = BTreeMap::new();
            let mut turn = seed as usize;
            while !g.is_over() {
                let r = if g.forming_government().is_some() {
                    g.form_government(g.default_government()).expect("forms")
                } else {
                    let options = g.available_options();
                    let option = options[turn % options.len()].0;
                    g.choose(option).expect("choice")
                };
                turn += 1;
                for v in &r.voices {
                    // A dilemma's own lines answer that decision alone.
                    if lines[v.line].dilemma.is_some() {
                        continue;
                    }
                    let mood = Mood::of(v.delta);
                    let pool = lines
                        .iter()
                        .filter(|l| {
                            l.dilemma.is_none() && l.faction == v.faction && l.mood == Some(mood)
                        })
                        .filter(|l| g.meets(&l.requires))
                        .count();
                    let heard = heard.entry((v.faction.clone(), mood)).or_default();
                    assert!(
                        !heard.iter().rev().take(pool / 2).any(|&x| x == v.line),
                        "seed {seed}: line {} again after {heard:?}",
                        v.line
                    );
                    // Nobody speaks twice more than anyone else.
                    let round = heard.len() / pool;
                    let times = heard.iter().filter(|&&x| x == v.line).count();
                    assert!(times <= round, "seed {seed}: {} after {heard:?}", v.line);
                    heard.push(v.line);
                }
            }
        }
    }

    #[test]
    fn everyone_has_a_byline_that_reads() {
        let mut l = content().voices.line[0].clone();
        assert_eq!(l.who(), "Mara, a docker in Selm");
        (l.job, l.place) = ("army wife".into(), "the Kessel border".into());
        assert_eq!(l.who(), "Mara, an army wife on the Kessel border");
        l.job = "university porter".into();
        assert_eq!(l.who(), "Mara, a university porter on the Kessel border");
    }

    /// Moving your record on tradition lands hardest in the Varn valley, so
    /// that is where the farmer who speaks lives.
    #[test]
    fn the_speaker_lives_where_the_faction_moved_most() {
        let content = content();
        let mut g = Game::new(content.clone(), 3);
        let start = g.records();
        assert!(
            content
                .most_moved_regions("farmers", &start, &g.records(), -1)
                .is_empty()
        );
        g.state.records.insert("tradition".into(), 30);
        let down = content.most_moved_regions("farmers", &start, &g.records(), -1);
        assert_eq!(down[0], "varn_valley");
        // Good news for them would have been loudest at the other end.
        let up = content.most_moved_regions("farmers", &start, &g.records(), 1);
        assert_eq!(up.last(), Some(&"varn_valley"));
        let mut aired = Aired::default();
        for seed in 0..20 {
            for f in ["workers", "retirees"] {
                let regions = ["north", "capital"];
                let mut aired = Aired::default();
                let lines = candidates(&content, None, f, Mood::Pleased);
                let i = speaker(&content, &lines, &regions, seed, &[], &mut aired);
                let line = &content.voices.line[i.expect("a line")];
                assert_eq!(line.region.as_deref(), Some("north"), "{f}");
            }
        }
        // Nobody from there: anyone will do.
        let lines = candidates(&content, None, "military", Mood::Angry);
        let i = speaker(&content, &lines, &["selm_coast"], 1, &[], &mut aired);
        assert!(i.is_some());
    }

    #[test]
    fn a_dilemma_line_replaces_the_pool() {
        let mut c = (*content()).clone();
        let d = c.dilemmas[0].id.clone();
        let label = c.dilemmas[0].options[0].label.clone();
        let line = |choice: Option<&str>, text: &str| Line {
            faction: "workers".into(),
            mood: None,
            dilemma: Some(d.clone()),
            choice: choice.map(str::to_string),
            name: "Mara".into(),
            job: "docker".into(),
            place: "Selm".into(),
            region: None,
            requires: Requirements::default(),
            text: text.into(),
        };
        c.voices.line.push(line(None, "any option"));
        c.voices.line.push(line(Some(&label), "this option"));
        let mut aired = Aired::default();
        let mut hear = |decision, mood| {
            let lines = candidates(&c, decision, "workers", mood);
            let i = speaker(&c, &lines, &[], 1, &[], &mut aired).unwrap();
            &c.voices.line[i]
        };
        let got = hear(Some((&d, &label)), Mood::Angry);
        assert_eq!(got.text, "this option");
        let got = hear(Some((&d, "other")), Mood::Pleased);
        assert_eq!(got.text, "any option");
        let got = hear(None, Mood::Pleased);
        assert!(got.dilemma.is_none());
    }
}
