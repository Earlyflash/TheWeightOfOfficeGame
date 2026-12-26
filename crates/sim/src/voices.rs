//! Voices from the street: after each decision, two or three ordinary
//! people from the factions it moved most say what they make of it, so a
//! choice lands on people rather than on a bar ("Workers −4").
//!
//! Lines live in `content/voices.toml`: a pool per faction and mood, plus
//! optional lines for one dilemma (or one option of it) that take the
//! pool's place. Lines take turns in an order drawn from the game's seed
//! (see [`crate::rotation`]), so nobody repeats themselves until their pool
//! runs out. Picking never touches the game's random stream, and the same
//! game always hears the same voices.

use crate::content::Content;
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
    /// What they said, without quotation marks.
    pub text: String,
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
            self.state.history.iter().rev().find(|o| o.by.is_none())
        };
        let mut moved: Vec<(usize, &str, i32)> = self
            .content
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
        r.voices = moved
            .into_iter()
            .filter_map(|(_, faction, delta)| {
                let line = pick(
                    &self.content,
                    decision.map(|o| (o.dilemma.as_str(), o.choice.as_str())),
                    faction,
                    Mood::of(delta),
                    self.state.seed,
                    &mut self.state.aired,
                )?;
                Some(Heard {
                    faction: faction.to_string(),
                    delta,
                    line,
                })
            })
            .collect();
    }
}

/// A line (by index) for `faction` in `mood`: the decision's own lines if it
/// has any for this faction (an option's lines before the dilemma's), else
/// the pool.
fn pick(
    content: &Content,
    decision: Option<(&str, &str)>,
    faction: &str,
    mood: Mood,
    seed: u64,
    aired: &mut Aired,
) -> Option<usize> {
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
    aired.next(seed, "voice", &candidates, &[])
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
    fn no_street_line_comes_back_until_its_pool_runs_out() {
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
                        .count();
                    let heard = heard.entry((v.faction.clone(), mood)).or_default();
                    assert!(
                        !heard.iter().rev().take(pool - 1).any(|&x| x == v.line),
                        "seed {seed}: line {} again after {heard:?}",
                        v.line
                    );
                    heard.push(v.line);
                }
            }
        }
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
            text: text.into(),
        };
        c.voices.line.push(line(None, "any option"));
        c.voices.line.push(line(Some(&label), "this option"));
        let mut aired = Aired::default();
        let mut hear = |decision, mood| {
            let i = pick(&c, decision, "workers", mood, 1, &mut aired).unwrap();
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
