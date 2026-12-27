//! `voices.toml`: the shipped lines are valid, and the validator catches
//! the mistakes a writer is likely to make.

use sim::Content;
use sim::validate::{Severity, validate};
use sim::voices::{Line, Mood};

fn content() -> Content {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content");
    Content::load_dir(dir).expect("content loads")
}

fn errors(c: &Content) -> Vec<String> {
    validate(c)
        .into_iter()
        .filter(|i| i.severity == Severity::Error)
        .map(|i| format!("{}: {}", i.location, i.message))
        .collect()
}

#[test]
fn shipped_voices_are_valid_and_cover_every_faction_and_mood() {
    let c = content();
    assert!(!c.voices.line.is_empty());
    let errs: Vec<_> = errors(&c)
        .into_iter()
        .filter(|e| e.contains("voices"))
        .collect();
    assert!(errs.is_empty(), "{errs:?}");
}

#[test]
fn validator_wants_every_mood_and_real_references() {
    let mut c = content();
    c.voices
        .line
        .retain(|l| !(l.faction == "military" && l.mood == Some(Mood::Angry)));
    c.voices.line.push(Line {
        requires: Default::default(),
        faction: "pirates".into(),
        mood: None,
        dilemma: Some("port_strike".into()),
        choice: Some("Sink the port".into()),
        name: "Bad".into(),
        job: String::new(),
        place: "Selm".into(),
        region: None,
        text: "Arr.".into(),
    });
    let errs = errors(&c);
    let has = |s: &str| errs.iter().any(|e| e.contains(s));
    assert!(has("faction 'military' has no angry line"), "{errs:?}");
    assert!(has("unknown faction 'pirates'"), "{errs:?}");
    assert!(has("has no option 'Sink the port'"), "{errs:?}");
    assert!(has("needs a job"), "{errs:?}");
}
