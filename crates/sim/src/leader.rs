//! The leader the player creates: a name, pronouns, an age, a portrait and
//! a name for their party (`content/leader.toml` has the suggestions).
//!
//! Cosmetic only, apart from the backgrounds the same file offers (see
//! [`crate::background`]), which are kept outside [`Leader`]. [`Content::with_leader`] writes the leader into the
//! words of the content a game runs on, so no rule ever reads it and the
//! same seed and choices play out the same whoever is in office. It is kept
//! in the save, but left out of replays: those get attached to bug reports,
//! and a player's own name is nobody else's business.

use crate::content::Content;
use serde::{Deserialize, Serialize, de::DeserializeOwned};

/// The longest names allowed, in characters: what the tightest screens
/// (the top bar, the results table) have room for.
pub const MAX_NAME: usize = 24;
pub const MAX_PARTY: usize = 20;
/// How old a leader can be on taking office.
pub const AGES: std::ops::RangeInclusive<u32> = 30..=85;
const DEFAULT_AGE: u32 = 52;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Pronouns {
    #[default]
    They,
    She,
    He,
}

/// Placeholders for the leader's pronouns, with the word for they, she and
/// he. `{were}` and `{have}` agree with a `{they}` before them.
pub const PRONOUN_WORDS: [(&str, [&str; 3]); 10] = [
    ("{they}", ["they", "she", "he"]),
    ("{They}", ["They", "She", "He"]),
    ("{them}", ["them", "her", "him"]),
    ("{their}", ["their", "her", "his"]),
    ("{Their}", ["Their", "Her", "His"]),
    ("{theirs}", ["theirs", "hers", "his"]),
    ("{Theirs}", ["Theirs", "Hers", "His"]),
    ("{themselves}", ["themselves", "herself", "himself"]),
    ("{were}", ["were", "was", "was"]),
    ("{have}", ["have", "has", "has"]),
];

impl Pronouns {
    pub const ALL: [Pronouns; 3] = [Pronouns::They, Pronouns::She, Pronouns::He];

    pub fn label(self) -> &'static str {
        match self {
            Pronouns::They => "they / them",
            Pronouns::She => "she / her",
            Pronouns::He => "he / him",
        }
    }

    /// `text` with every pronoun placeholder filled in.
    pub fn fill(self, text: &str) -> String {
        PRONOUN_WORDS
            .iter()
            .fold(text.to_string(), |t, (tag, words)| {
                t.replace(tag, words[self as usize])
            })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Leader {
    /// Full name. Empty = known by title alone ("the President").
    pub name: String,
    pub pronouns: Pronouns,
    /// On taking office.
    pub age: u32,
    /// Portrait art key, as in [`LeaderChoices::portraits`].
    pub portrait: String,
    /// The party's name. Empty = the one in `world.toml`.
    pub party: String,
}

impl Leader {
    /// This leader with names safe to print anywhere: plain letters, single
    /// spaces and within the length limits, and an age within [`AGES`].
    pub fn tidy(&self) -> Leader {
        let party = tidy_name(&self.party, MAX_PARTY);
        // Texts say "the Civic Union", so the name goes without its own.
        let party = match party.get(..4) {
            Some(the) if the.eq_ignore_ascii_case("the ") => party[4..].to_string(),
            _ => party,
        };
        Leader {
            name: tidy_name(&self.name, MAX_NAME),
            pronouns: self.pronouns,
            age: self.age.clamp(*AGES.start(), *AGES.end()),
            portrait: self.portrait.clone(),
            party,
        }
    }

    /// The last word of the name, as a headline would print it. `None`
    /// without a name.
    pub fn surname(&self) -> Option<&str> {
        self.name.split_whitespace().last()
    }
}

/// Whether `c` can be typed in a leader's or party's name.
pub fn allowed(c: char) -> bool {
    // Latin-1 letters: the accents every font in the game can draw.
    c.is_ascii_alphabetic()
        || matches!(c, ' ' | '-' | '\'')
        || (c.is_alphabetic() && ('À'..='ÿ').contains(&c))
}

fn tidy_name(s: &str, max: usize) -> String {
    let letters: String = s.chars().filter(|&c| allowed(c)).collect();
    let joined = letters.split_whitespace().collect::<Vec<_>>().join(" ");
    let cut: String = joined.chars().take(max).collect();
    // A "name" of nothing but hyphens is no name.
    if cut.chars().any(char::is_alphabetic) {
        cut.trim().to_string()
    } else {
        String::new()
    }
}

/// `content/leader.toml`: what the player is offered. The first of each
/// list is the default. Empty when the file is missing.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LeaderChoices {
    pub names: Vec<String>,
    pub parties: Vec<String>,
    /// Art keys: `content/portraits/<id>.png`.
    pub portraits: Vec<String>,
    /// What you can have been before politics. Unlike the rest, these
    /// change how a game plays.
    #[serde(default)]
    pub background: Vec<crate::background::Background>,
}

impl LeaderChoices {
    /// The leader a player who changes nothing gets.
    pub fn default_leader(&self) -> Leader {
        let first = |v: &[String]| v.first().cloned().unwrap_or_default();
        Leader {
            name: first(&self.names),
            pronouns: Pronouns::default(),
            age: DEFAULT_AGE,
            portrait: first(&self.portraits),
            party: first(&self.parties),
        }
    }
}

/// `text` with the leader named: "the President" (or "the {leader}")
/// becomes "President Hale" the first time and stays "the President" after
/// that, as a newspaper would, and a bare "{leader}" becomes "Hale".
fn name_leader(text: &str, title: &str, surname: Option<&str>) -> String {
    let text = text.replace("he {leader}", &format!("he {title}"));
    let Some(surname) = surname else {
        return text.replace("{leader}", title);
    };
    let the = format!("he {title}");
    let first = text.match_indices(&the).find_map(|(at, _)| {
        // `at` is the "h": there must be a whole word "the" before it and
        // no more letters ("the Presidential palace") after it.
        let start = text[..at].strip_suffix(['t', 'T'])?;
        let end = at + the.len();
        let whole = !start.ends_with(char::is_alphanumeric)
            && !text[end..].starts_with(char::is_alphanumeric);
        whole.then_some((start.len(), end))
    });
    let text = match first {
        Some((start, end)) => {
            format!("{}{title} {surname}{}", &text[..start], &text[end..])
        }
        None => text,
    };
    text.replace("{leader}", surname)
}

/// `value` with `change` applied to every string in it (never to a key).
/// `None` if nothing changed.
pub(crate) fn reword<T: Serialize + DeserializeOwned>(
    value: &T,
    change: &impl Fn(&str) -> String,
) -> Option<T> {
    fn walk(v: &mut serde_json::Value, change: &impl Fn(&str) -> String) -> bool {
        match v {
            serde_json::Value::String(s) => {
                let new = change(s);
                let changed = new != *s;
                *s = new;
                changed
            }
            serde_json::Value::Array(a) => a.iter_mut().fold(false, |c, v| walk(v, change) | c),
            serde_json::Value::Object(o) => o.values_mut().fold(false, |c, v| walk(v, change) | c),
            _ => false,
        }
    }
    let mut v = serde_json::to_value(value).ok()?;
    walk(&mut v, change)
        .then(|| serde_json::from_value(v).ok())
        .flatten()
}

impl Content {
    /// This content with `leader` in office: their party's name in the
    /// election model, and their name and party in the dilemmas and papers.
    /// The version stays the same, because nothing a rule reads has changed.
    /// Call it on content without a leader.
    pub fn with_leader(&self, leader: &Leader) -> Content {
        let mut leader = leader.tidy();
        let mut out = self.clone();
        let old = self.world.election.party.clone();
        if leader.party.is_empty() || self.is_rival(&leader.party) {
            leader.party.clone_from(&old);
        }
        let title = &self.world.game.leader_title;
        let change = |s: &str| {
            let s = if old.is_empty() {
                s.to_string()
            } else {
                s.replace(&old, &leader.party)
            };
            name_leader(&s, title, leader.surname())
        };
        out.reword_stories(&change);
        out.world.election.party.clone_from(&leader.party);
        out.leader = Some(leader);
        out
    }

    /// Apply `change` to every string in the dilemmas and the papers.
    pub(crate) fn reword_stories(&mut self, change: &impl Fn(&str) -> String) {
        for d in &mut self.dilemmas {
            if let Some(mut new) = reword(d, change) {
                // None of these is serialised, so all are carried over.
                new.source.clone_from(&d.source);
                new.image.clone_from(&d.image);
                for (c, old) in new.options.iter_mut().zip(&d.options) {
                    c.english = old.english.as_deref().map(change);
                }
                *d = new;
            }
        }
        if let Some(press) = reword(&self.press, change) {
            self.press = press;
        }
    }

    /// Whether `party` is already the name of an opposition party.
    pub fn is_rival(&self, party: &str) -> bool {
        let party = party.trim().to_lowercase();
        self.world
            .election
            .parties
            .iter()
            .any(|p| p.name.to_lowercase() == party)
    }

    /// `text` with `{leader}`, `{party}` and the pronoun placeholders
    /// ([`PRONOUN_WORDS`]) filled in: the player's leader, or an unnamed
    /// "President" known as "they".
    /// `again`: earlier words have already named them, so they go by title
    /// alone.
    pub fn leader_text(&self, text: &str, again: bool) -> String {
        let leader = self.leader.as_ref();
        let named = name_leader(
            text,
            &self.world.game.leader_title,
            leader.and_then(Leader::surname).filter(|_| !again),
        );
        leader
            .map_or(Pronouns::They, |l| l.pronouns)
            .fill(&named.replace("{party}", &self.world.election.party))
    }

    /// How a letter addresses the leader: "President Hale", or "President".
    pub fn leader_address(&self) -> String {
        let title = &self.world.game.leader_title;
        match self.leader.as_ref().and_then(Leader::surname) {
            Some(s) => format!("{title} {s}"),
            None => title.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_tidied() {
        let l = Leader {
            name: "  Zoë   O'Hara-Lind {x}\n9 ".into(),
            pronouns: Pronouns::She,
            age: 12,
            portrait: "leader_1".into(),
            party: "the Very Long Name Of A Party".into(),
        }
        .tidy();
        assert_eq!(l.name, "Zoë O'Hara-Lind x");
        assert_eq!(l.party, "Very Long Name O");
        assert_eq!(l.age, *AGES.start());
        assert_eq!(tidy_name(" - ' ", MAX_NAME), "");
        assert!(!allowed('×') && !allowed('Ж') && allowed('é'));
    }

    #[test]
    fn the_leader_is_named_once_then_goes_by_title() {
        let f = |s| name_leader(s, "President", Some("Hale"));
        assert_eq!(
            f("The {leader} won. Then the {leader}'s luck ran out."),
            "President Hale won. Then the President's luck ran out."
        );
        assert_eq!(f("Fury as {leader} digs in"), "Fury as Hale digs in");
        assert_eq!(
            f("at the President's request"),
            "at President Hale's request"
        );
        // Not the title, or not a whole word.
        assert_eq!(f("the Presidential car"), "the Presidential car");
        assert_eq!(f("bathe President"), "bathe President");
        assert_eq!(
            name_leader("The {leader} left. {leader} out", "President", None),
            "The President left. President out"
        );
    }

    #[test]
    fn pronouns_agree() {
        let s = "{They} {have} gone; {they} {were} tired of {their} job and {themselves}.";
        assert_eq!(
            Pronouns::They.fill(s),
            "They have gone; they were tired of their job and themselves."
        );
        assert_eq!(
            Pronouns::She.fill(s),
            "She has gone; she was tired of her job and herself."
        );
        assert_eq!(
            Pronouns::He.fill(s),
            "He has gone; he was tired of his job and himself."
        );
    }
}
