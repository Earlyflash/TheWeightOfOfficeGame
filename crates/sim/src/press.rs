//! "The morning papers": how two rival papers reported your last decision,
//! built from `content/press.toml`.
//!
//! Each paper has a slant. Its headline is friendly, neutral or harsh
//! depending on how far the option's `lean` agrees with that slant and on
//! the Press meter after the choice. A hostile press shows as harsh
//! headlines from both sides. Templates take turns in an order drawn from
//! the seed (see [`crate::rotation`]), not from the game's RNG, so adding
//! papers never changes how a seed plays. An option may override a side's headline with
//! `headline_left` / `headline_right`, used while the Press meter leaves
//! that paper's tone where a neutral press would put it. Under the
//! headline each paper prints the opening of its article, picked from
//! `[[opening]]` the same way.
//!
//! A `secret` option is one nobody outside the room knows about. The papers
//! can't judge what they haven't heard of, so both stay neutral, run the
//! option's own headlines (what the public can see) and open with one of
//! the openings marked `secret`, which never name the choice.
//!
//! After a secret briefing (see [`crate::classified`]) the decision is known
//! and only the reason isn't: the papers judge it as usual, but always run
//! the option's own headlines, and an opening's {choice} is its `headline`.

use crate::content::{Choice, Requirements};
use crate::rotation::Aired;
use serde::{Deserialize, Serialize};

/// How a paper took the decision.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tone {
    Friendly,
    Neutral,
    Harsh,
}

impl Tone {
    pub const ALL: [Tone; 3] = [Tone::Friendly, Tone::Neutral, Tone::Harsh];
}

/// Which side of politics a template is written for.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    #[default]
    Any,
    Left,
    Right,
}

/// One invented newspaper.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Paper {
    pub id: String,
    pub name: String,
    /// -3 (left) .. +3 (right). Never 0: a paper has a side.
    pub slant: i32,
    /// A line under the masthead.
    #[serde(default)]
    pub motto: String,
}

impl Paper {
    pub fn side(&self) -> Side {
        if self.slant < 0 {
            Side::Left
        } else {
            Side::Right
        }
    }
}

/// A headline pattern. Placeholders: {choice} (the option, as a
/// headline), {title} (the dilemma), {leader}, {country}.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Template {
    pub tone: Tone,
    #[serde(default)]
    pub side: Side,
    pub text: String,
    /// An opening for the morning after a `secret` option, kept for those.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub secret: bool,
    /// Printed only while this holds, e.g. about a last leader
    /// (`inherited_` flags, see [`crate::inheritance`]).
    #[serde(default, skip_serializing_if = "Requirements::is_empty")]
    pub requires: Requirements,
}

/// `content/press.toml`. Empty when the file is missing.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Press {
    /// Press meter points per tone step: at 50 the meter is neutral, and
    /// each `press_step` above or below shifts every paper one step
    /// friendlier or harsher.
    #[serde(default = "default_step")]
    pub press_step: i32,
    #[serde(default)]
    pub paper: Vec<Paper>,
    #[serde(default)]
    pub template: Vec<Template>,
    /// Article openings: two or three sentences printed under a paper's
    /// headline, in its own voice. Same shape and placeholders as
    /// [`Template`]; picked by tone and side the same way.
    #[serde(default)]
    pub opening: Vec<Template>,
}

fn default_step() -> i32 {
    20
}

/// How the press feels: the Press meter, and each paper's goodwill towards
/// you (paper id -> points, see [`crate::newsroom`]; missing = 0).
#[derive(Debug, Clone, Copy)]
pub struct Mood<'a> {
    pub press: i32,
    pub goodwill: &'a std::collections::BTreeMap<String, i32>,
}

impl Mood<'static> {
    /// The Press meter alone, every paper neutral towards you.
    pub fn meter(press: i32) -> Self {
        static NONE: std::collections::BTreeMap<String, i32> = std::collections::BTreeMap::new();
        Mood {
            press,
            goodwill: &NONE,
        }
    }
}

/// One paper's front page on a decision.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FrontPage {
    pub paper: String,
    pub motto: String,
    pub tone: Tone,
    pub headline: String,
    /// The first lines of the paper's article under the headline. Empty
    /// when press.toml has no opening for this paper's tone and side.
    #[serde(default)]
    pub opening: String,
}

/// How a paper of `slant` takes an option of `lean` with the Press meter
/// at `press`. Agreement counts in whole steps: a left paper (-2) on a
/// left option (-2) scores +4/3 ≈ +1; a hostile press pulls everyone down.
pub fn tone(slant: i32, lean: i32, press: i32, step: i32) -> Tone {
    tone_with(slant, lean, press, step, 0)
}

/// [`tone`] for a paper with `goodwill` towards you (see
/// [`crate::newsroom`]): each point is one step friendlier or harsher.
pub fn tone_with(slant: i32, lean: i32, press: i32, step: i32, goodwill: i32) -> Tone {
    // Score in thirds, to keep it in integers: agreement is slant*lean/3,
    // the meter is (press-50)/step.
    let step = step.max(1);
    let score3 = slant.signum() * lean * slant.abs() + 3 * (press - 50) / step + 3 * goodwill;
    match score3 {
        s if s >= 3 => Tone::Friendly,
        s if s <= -3 => Tone::Harsh,
        _ => Tone::Neutral,
    }
}

/// An option label as a headline: first letter capitalised, no full stop.
pub fn as_headline(s: &str) -> String {
    let t = s.trim().trim_end_matches('.');
    let mut c = t.chars();
    match c.next() {
        Some(f) => f.to_uppercase().chain(c).collect(),
        None => String::new(),
    }
}

/// The templates (by index) a paper on `side` can print in `tone`, after a
/// `secret` option or an ordinary one, while what they require `holds`.
fn pool(
    templates: &[Template],
    tone: Tone,
    side: Side,
    secret: bool,
    holds: &dyn Fn(&Requirements) -> bool,
) -> Vec<usize> {
    templates
        .iter()
        .enumerate()
        .filter(|(_, t)| {
            t.secret == secret
                && t.tone == tone
                && (t.side == Side::Any || t.side == side)
                && holds(&t.requires)
        })
        .map(|(i, _)| i)
        .collect()
}

/// Every paper's front page on `choice` in dilemma `title`, in the press's
/// `mood`. `seed` and `aired` keep the papers from repeating themselves:
/// whatever is printed is marked there. `holds` says whether a line's
/// `requires` does. Empty without press content.
#[allow(clippy::too_many_arguments)]
pub fn front_pages(
    press_def: &Press,
    vars: &[(&str, &str)],
    title: &str,
    choice: &Choice,
    mood: Mood,
    seed: u64,
    aired: &mut Aired,
    holds: &dyn Fn(&Requirements) -> bool,
) -> Vec<FrontPage> {
    let Mood { press, goodwill } = mood;
    // With the reason a secret the papers name the decision as it looks from
    // outside, since the option's label may say more, and judge it on that.
    let kept = choice.unexplained.is_some();
    let seen = choice.headline.as_deref().filter(|_| kept);
    let label = as_headline(seen.unwrap_or(&choice.label));
    // Today's lines, so rivals sharing a pool never print the same words.
    let (mut headlines, mut openings) = (Vec::new(), Vec::new());
    press_def
        .paper
        .iter()
        .filter_map(|p| {
            let g = goodwill.get(&p.id).copied().unwrap_or(0);
            let tone = if choice.secret {
                Tone::Neutral
            } else {
                tone_with(p.slant, choice.lean, press, press_def.press_step, g)
            };
            // An authored headline is written for a press that's neither
            // warm nor hostile; once the meter moves the tone, templates
            // take over so the words match the mood.
            let usual = self::tone(p.slant, choice.lean, 50, press_def.press_step);
            let authored = match p.side() {
                Side::Left => choice.headline_left.as_deref(),
                Side::Right => choice.headline_right.as_deref(),
                Side::Any => None,
            }
            .map(str::trim)
            .filter(|s| !s.is_empty() && (choice.secret || kept || tone == usual));
            let text = match authored {
                Some(t) => t.to_string(),
                None => {
                    let pool = pool(&press_def.template, tone, p.side(), false, holds);
                    let i = aired.next(seed, "headline", &pool, &headlines)?;
                    headlines.push(i);
                    press_def.template[i].text.clone()
                }
            };
            let fill = |t: &str| {
                let mut t = t.replace("{choice}", &label).replace("{title}", title);
                for (k, v) in vars {
                    t = t.replace(&format!("{{{k}}}"), v);
                }
                t
            };
            let pool = pool(&press_def.opening, tone, p.side(), choice.secret, holds);
            let opening = aired
                .next(seed, "opening", &pool, &openings)
                .map(|i| {
                    openings.push(i);
                    fill(&press_def.opening[i].text)
                })
                .unwrap_or_default();
            Some(FrontPage {
                paper: p.name.clone(),
                motto: p.motto.clone(),
                tone,
                headline: fill(&text),
                opening,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn papers_agree_with_their_own_side() {
        // A neutral press: a left paper likes a left option, a right paper
        // doesn't, and a centrist option is neutral to both.
        assert_eq!(tone(-2, -2, 50, 20), Tone::Friendly);
        assert_eq!(tone(2, -2, 50, 20), Tone::Harsh);
        assert_eq!(tone(-2, 0, 50, 20), Tone::Neutral);
        assert_eq!(tone(2, 3, 50, 20), Tone::Friendly);
        // A mild lean isn't enough on its own.
        assert_eq!(tone(-2, -1, 50, 20), Tone::Neutral);
    }

    #[test]
    fn a_hostile_press_cools_even_friends() {
        assert_eq!(tone(-2, 0, 10, 20), Tone::Harsh);
        assert_eq!(tone(-2, -2, 10, 20), Tone::Neutral);
        assert_eq!(tone(2, -1, 90, 20), Tone::Friendly);
    }

    #[test]
    fn goodwill_warms_a_paper() {
        assert_eq!(tone_with(2, -2, 50, 20, 0), Tone::Harsh);
        assert_eq!(tone_with(2, -2, 50, 20, 1), Tone::Neutral);
        assert_eq!(tone_with(-2, 0, 50, 20, -1), Tone::Harsh);
    }

    #[test]
    fn headline_is_capitalised_without_stop() {
        assert_eq!(as_headline("ration water."), "Ration water");
    }
}
