//! Who a dilemma's text means by a minister's name.
//!
//! The cabinet changes hands: ministers resign, are sacked, swap seats or
//! make way for a coalition partner's. A text about the *job* names its
//! holder with a placeholder, filled in when it is shown:
//! `{minister:finance}` is their full name and `{surname:finance}` their
//! surname. A text about the *person* written into `world.toml` names them
//! outright, and says when it is true with `requires.in_post` (they still
//! hold their own seat) or `requires.out_of_post` (they have left the
//! cabinet). [`check`] rejects a name with neither, except in a delayed
//! effect that says they leave the cabinet (`leaves`).

use crate::content::{Content, Dilemma, Requirements};
use crate::game::{Game, Sacking, TurnReport};
use serde_json::Value;

/// Where a placeholder is filled in: the paths of a dilemma's texts that
/// are only ever shown as part of a game. Titles and labels are also listed
/// outside one (Your record, the papers), so they can't have any.
const FILLED: [&str; 10] = [
    ".text",
    ".deferred.text",
    ".urgent.text",
    ".callbacks.text",
    ".options.outcome",
    ".options.why.*",
    ".options.unexplained.text",
    ".options.delayed.text",
    ".options.callbacks.text",
    ".options.callbacks.delayed.text",
];

fn surname(name: &str) -> &str {
    name.rsplit(' ').next().unwrap_or(name)
}

/// `text` with every `{minister:<seat>}` and `{surname:<seat>}` filled in
/// from `name(seat)`. A seat it doesn't know stays as written.
fn fill(text: &str, name: impl Fn(&str) -> Option<String>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('{') {
        let (before, tag) = rest.split_at(at);
        out.push_str(before);
        let end = tag.find('}').map_or(tag.len(), |e| e + 1);
        let (tag, after) = tag.split_at(end);
        let inner = tag.trim_start_matches('{').trim_end_matches('}');
        let named = inner.split_once(':').and_then(|(kind, seat)| {
            let n = name(seat)?;
            match kind {
                "minister" => Some(n),
                // "the acting Foreign Minister" has no surname.
                "surname" if n.starts_with("the ") => Some(n),
                "surname" => Some(surname(&n).to_string()),
                _ => None,
            }
        });
        match named {
            Some(n) => {
                let before = out.trim_end();
                let starts = before.is_empty() || before.ends_with(['.', '!', '?']);
                match n.strip_prefix("the ").filter(|_| starts) {
                    Some(n) => out.extend(["The ", n]),
                    None => out.push_str(&n),
                }
            }
            None => out.push_str(tag),
        }
        rest = after;
    }
    out.push_str(rest);
    out
}

impl Content {
    /// `text` with the ministers named as on the first day: everyone from
    /// `world.toml` in their own seat.
    pub fn name_first_ministers(&self, text: &str) -> String {
        let text = self.name_first_seat(text);
        fill(&text, |seat| Some(self.advisor(seat)?.name.clone()))
    }
}

impl Game {
    /// `text` with `{minister:<seat>}` and `{surname:<seat>}` filled in with
    /// whoever holds the seat now ("the acting ..." if nobody does), and the
    /// by-election's tags (see [`crate::byelection`]) with the vacant one.
    pub fn name_ministers(&self, text: &str) -> String {
        fill(&self.name_seat(text), |seat| {
            let role = &self.content.advisor(seat)?.role;
            Some(if self.in_cabinet(seat) {
                self.minister_name(seat).to_string()
            } else {
                format!("the acting {role}")
            })
        })
    }

    /// Whether the minister `world.toml` puts in `seat` still holds it.
    pub fn in_post(&self, seat: &str) -> bool {
        self.in_cabinet(seat) && self.person(seat) == (seat, 0)
    }

    /// Whether the minister `world.toml` puts in `seat` has left the
    /// cabinet, rather than moved to another department.
    pub fn out_of_post(&self, seat: &str) -> bool {
        let mut seats = self.content.world.advisors.iter().map(|a| a.id.as_str());
        !seats.any(|s| self.in_cabinet(s) && self.person(s) == (seat, 0))
    }

    /// The minister `world.toml` puts in `home` leaves the cabinet from
    /// whichever seat they hold now, and the next in line takes it. It is
    /// neither a resignation nor a sacking: it costs nothing by itself and
    /// sets no flag. The delayed effect that `leaves` tells the news.
    pub(crate) fn leave_office(&mut self, home: &str, report: &mut TurnReport) {
        let seats = self.content.world.advisors.iter().map(|a| a.id.clone());
        let held = |s: &String| self.in_cabinet(s) && self.person(s) == (home, 0);
        let Some(seat) = seats.into_iter().find(held) else {
            return;
        };
        let name = self.minister_name(&seat).to_string();
        self.state.departed.push(Sacking {
            turn: self.state.turn,
            holder: self.state.appointed.get(&seat).copied().unwrap_or(0),
            advisor: seat.clone(),
            name: name.clone(),
        });
        self.leaker_leaves(&seat);
        self.appoint_successor(&seat, name, report);
    }

    /// The part of [`Game::meets`] about who is still in post.
    pub(crate) fn posts_hold(&self, r: &Requirements) -> bool {
        r.in_post.iter().all(|s| self.in_post(s))
            && r.out_of_post.iter().all(|s| self.out_of_post(s))
    }

    /// Whether a paper on your desk is about the minister in `seat`, so they
    /// can't be moved until it is dealt with.
    pub(crate) fn on_desk(&self, seat: &str) -> bool {
        let about = |d: &&Dilemma| d.requires.in_post.iter().any(|s| s == seat);
        self.papers().iter().any(about)
    }
}

/// The seats a text at this point may name: those in the `requires` of
/// everything around it.
fn guards(v: &Value, around: &[String]) -> Vec<String> {
    let mut out = around.to_vec();
    for key in ["in_post", "out_of_post"] {
        let list = v.get("requires").and_then(|r| r.get(key));
        let seats = list.and_then(Value::as_array).into_iter().flatten();
        out.extend(seats.filter_map(Value::as_str).map(str::to_string));
    }
    // A delayed effect that takes a minister away lands only if they are there.
    let leaves = v.get("leaves").and_then(Value::as_str);
    out.extend(leaves.map(str::to_string));
    out
}

fn walk(v: &Value, path: &str, around: &[String], found: &mut impl FnMut(&str, &str, &[String])) {
    match v {
        Value::String(s) => found(path, s, around),
        Value::Array(a) => a.iter().for_each(|v| walk(v, path, around, found)),
        Value::Object(o) => {
            let around = guards(v, around);
            for (k, v) in o {
                let any = path == ".options.why";
                walk(
                    v,
                    &format!("{path}.{}", if any { "*" } else { k }),
                    &around,
                    found,
                );
            }
        }
        _ => {}
    }
}

/// Whether `text` has `word` in it as a whole word.
fn has_word(text: &str, word: &str) -> bool {
    text.match_indices(word).any(|(at, _)| {
        !text[..at].ends_with(char::is_alphanumeric)
            && !text[at + word.len()..].starts_with(char::is_alphanumeric)
    })
}

/// Every dilemma text that names a minister without saying when that is
/// true, and every placeholder that would be shown as written.
pub(crate) fn check(c: &Content) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let advisors = &c.world.advisors;
    for d in &c.dilemmas {
        let Ok(json) = serde_json::to_value(d) else {
            continue;
        };
        let loc = format!("dilemma '{}'", d.id);
        walk(&json, "", &[], &mut |path, text, around| {
            let at = path.trim_start_matches('.');
            if [".in_post", ".out_of_post", ".leaves"]
                .iter()
                .any(|k| path.ends_with(k))
            {
                if c.advisor(text).is_none() {
                    out.push((loc.clone(), format!("{at}: unknown minister '{text}'")));
                }
                return;
            }
            for a in advisors {
                let first = has_word(text, surname(&a.name));
                if first && !around.contains(&a.id) {
                    out.push((
                        loc.clone(),
                        format!(
                            "{at}: names {}, who may have left the post; use {{minister:{id}}} \
                             or {{surname:{id}}}, or require in_post or out_of_post = [\"{id}\"]",
                            a.name,
                            id = a.id
                        ),
                    ));
                }
                for s in a.successors.iter().filter(|s| has_word(text, &s.name)) {
                    out.push((
                        loc.clone(),
                        format!("{at}: names {}, who may never take office", s.name),
                    ));
                }
            }
            let tagged = ["{minister", "{surname"].iter().any(|t| text.contains(t));
            if !tagged {
                return;
            }
            if !FILLED.contains(&path) {
                let msg = format!("{at}: a minister's placeholder isn't filled in here");
                out.push((loc.clone(), msg));
            }
            let left = c.name_first_ministers(text);
            if left.contains("{minister") || left.contains("{surname") {
                let msg = format!("{at}: placeholder for an unknown minister in '{text}'");
                out.push((loc.clone(), msg));
            }
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placeholders_name_the_holder() {
        let who = |seat: &str| match seat {
            "health" => Some("Dr. Oskar Lind".to_string()),
            "foreign" => Some("the acting Foreign Minister".to_string()),
            _ => None,
        };
        let f = |t| fill(t, who);
        assert_eq!(
            f("{minister:health} waits. {surname:health}'s ward is full."),
            "Dr. Oskar Lind waits. Lind's ward is full."
        );
        assert_eq!(
            f("{surname:foreign} waits, says {minister:foreign}."),
            "The acting Foreign Minister waits, says the acting Foreign Minister."
        );
        assert_eq!(
            f("{leader} {minister:nobody} {open"),
            "{leader} {minister:nobody} {open"
        );
    }

    #[test]
    fn names_are_whole_words() {
        assert!(has_word("Brand's memo", "Brand"));
        assert!(!has_word("Brandy", "Brand"));
        assert!(!has_word("a new brand", "Brand"));
    }
}
