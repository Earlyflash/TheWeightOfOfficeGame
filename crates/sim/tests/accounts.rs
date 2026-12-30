//! Conflicting briefings (#210): two ministers disagree about the facts, you
//! may believe one, and the truth comes out later.

use sim::game::GameError;
use sim::validate::{Severity, validate};
use sim::{ClueSource, Content, Game, Replay, SaveGame};
use std::sync::Arc;

const WORLD: &str = r#"
[game]
title = "Test"
country = "Testland"
turns_per_term = 12
terms = 2

[briefings.backing]
trusted = 2
doubted = 3
text = "You believe {minister}."
right_effects = { press = 2 }
right_text = "You were ready, thanks to {minister}."
wrong_effects = { press = -3 }
wrong_text = "You trusted {minister}."
clue_text = "You could have seen {clue}."

[briefings.writing]
cost = 2
true_signs = 0.9
false_signs = 0.15
false_shading = 0.6
false_most = 0.75
signed_wrong_text = "{minister} signed it."
leaked_effects = { press = -2 }
leaked_text = "The note from {minister} is out."
[briefings.writing.lines.hawk]
signs = ["Hawk signs.", "Hawk signs twice."]
hedges = ["Hawk hedges.", "Hawk hedges twice."]
[briefings.writing.lines.dove]
signs = ["Dove signs.", "Dove signs twice."]
hedges = ["Dove hedges.", "Dove hedges twice."]

[cabinet]
resign_below = 5
overruled = 0

[[stats]]
id = "treasury"
name = "Treasury"
start = 50

[[stats]]
id = "press"
name = "Press"
start = 50

[[factions]]
id = "people"
name = "People"
start = 80
weight = 1.0

[[advisors]]
id = "hawk"
name = "Hawk"
role = "Minister of War"

[[advisors]]
id = "dove"
name = "Dove"
role = "Minister of Peace"
"#;

const DILEMMAS: &str = r#"
[[dilemma]]
id = "crowd"
title = "The Crowd"
text = "How many are there?"
once = false

[dilemma.briefings]
in_turns = 2
[[dilemma.briefings.accounts]]
advisor = "hawk"
text = "A few hundred."
truth = "It was a few hundred."
[[dilemma.briefings.accounts]]
advisor = "dove"
text = "Thousands."
truth = "It was thousands."

[[dilemma.options]]
label = "Clear them"
outcome = "Cleared."
effects = { treasury = -1 }
why = { treasury = "Overtime." }
advice = [{ advisor = "dove", stance = "against", text = "Cruel." }]
[dilemma.options.if_right]
hawk = { text = "Nobody minds.", effects = { people = -4 } }
dove = { text = "Everybody minds.", effects = { people = -10 } }

[[dilemma.options]]
label = "Leave them"
outcome = "Left."
effects = { treasury = -2 }
why = { treasury = "Mess." }
advice = [{ advisor = "hawk", stance = "against", text = "Weak." }]
[dilemma.options.if_right]
hawk = { text = "They grow.", effects = { treasury = -3 } }
dove = { text = "They go home.", effects = { people = 1 } }
"#;

fn content_with(world: &str, dilemmas: &str) -> Arc<Content> {
    Arc::new(Content::from_strs(world, &[dilemmas]).unwrap())
}

fn content() -> Arc<Content> {
    content_with(WORLD, DILEMMAS)
}

/// Which account (0 or 1) was true in the first conflict of `seed`, with
/// `back` believed; and the game after the truth came out.
fn play(c: &Arc<Content>, seed: u64, back: Option<&str>) -> (usize, Game) {
    let mut g = Game::new(Arc::clone(c), seed);
    g.back(back).unwrap();
    let r = g.choose(0).unwrap();
    assert!(r.events.is_empty(), "too early: {:?}", r.events);
    assert_eq!(g.track_record("hawk"), (0, 0));
    g.choose(1).unwrap();
    let truth = g.state.conflicts[0].truth;
    (truth, g)
}

/// The first seed whose first conflict `truth` is true in.
fn seed_where(c: &Arc<Content>, truth: usize) -> u64 {
    (0..100).find(|s| play(c, *s, None).0 == truth).unwrap()
}

#[test]
fn the_test_content_is_valid() {
    let errors: Vec<_> = validate(&content())
        .into_iter()
        .filter(|i| i.severity == Severity::Error)
        .collect();
    assert!(errors.is_empty(), "{errors:?}");
}

#[test]
fn the_truth_changes_what_the_decision_leads_to() {
    let c = content();
    for (truth, people, line) in [
        (0, 76, "It was a few hundred. Nobody minds."),
        (1, 70, "It was thousands. Everybody minds."),
    ] {
        let (_, g) = play(&c, seed_where(&c, truth), None);
        let e = g.state.log.iter().find(|e| e.origin.is_some()).unwrap();
        assert_eq!(e.text, line);
        assert_eq!(e.origin.as_ref().unwrap().choice, "Clear them");
        assert_eq!(g.value("people"), people);
        assert_eq!(g.value("press"), 50, "believing nobody costs nothing");
    }
}

/// The dilemma again, with a flag for Dove being right.
fn flagged() -> String {
    let truth = "truth = \"It was thousands.\"";
    DILEMMAS.replace(
        truth,
        &format!("{truth}\nset_flags = [\"it_was_thousands\"]"),
    )
}

#[test]
fn an_account_that_proves_right_sets_its_flag() {
    let c = content_with(WORLD, &flagged());
    let says = |c: &Content| {
        validate(c)
            .iter()
            .map(|i| format!("{} {}", i.location, i.message))
            .collect::<String>()
    };
    assert!(says(&c).contains("it_was_thousands"), "nothing reads it");
    for truth in [0, 1] {
        let seed = seed_where(&c, truth);
        let mut g = Game::new(Arc::clone(&c), seed);
        g.choose(0).unwrap();
        let known = |g: &Game| g.state.flags.contains("it_was_thousands");
        assert!(!known(&g), "not before the truth is out");
        g.choose(1).unwrap();
        assert_eq!(known(&g), truth == 1);
    }
    let both = flagged().replace(
        "truth = \"It was a few hundred.\"",
        "truth = \"It was a few hundred.\"\nset_flags = [\"it_was_thousands\"]",
    );
    let c = content_with(WORLD, &both);
    assert!(says(&c).contains("set the same flag"));
}

#[test]
fn believing_the_right_minister_pays_and_the_wrong_one_costs() {
    let c = content();
    let seed = seed_where(&c, 1);
    let (_, right) = play(&c, seed, Some("dove"));
    assert_eq!(right.value("people"), 75, "the loss is halved");
    assert_eq!(right.value("press"), 52);
    let (truth, wrong) = play(&c, seed, Some("hawk"));
    assert_eq!(truth, 1, "what you believe doesn't change the truth");
    assert_eq!(wrong.value("people"), 70);
    assert_eq!(wrong.value("press"), 47);
    let e = wrong.state.log.iter().find(|e| e.origin.is_some()).unwrap();
    assert!(e.text.ends_with("You trusted Hawk."), "{}", e.text);
}

#[test]
fn the_minister_you_doubt_minds() {
    let c = content();
    let mut g = Game::new(Arc::clone(&c), 1);
    let d = g.current_dilemma().unwrap().clone();
    let plain = g.cabinet_deltas(&d, 1);
    g.back(Some("dove")).unwrap();
    let backed = g.cabinet_deltas(&d, 1);
    let get = |m: &std::collections::BTreeMap<String, i32>, k: &str| m.get(k).copied().unwrap_or(0);
    assert_eq!(get(&backed, "dove"), get(&plain, "dove") + 2);
    assert_eq!(get(&backed, "hawk"), get(&plain, "hawk") - 3);
    let r = g.choose(1).unwrap();
    assert_eq!(r.outcome, "Left. You believe Dove.");
    assert_eq!(g.backing(), None, "it was about that dilemma only");
}

#[test]
fn track_records_count_every_tested_account() {
    let c = content();
    let mut g = Game::new(Arc::clone(&c), 5);
    for _ in 0..8 {
        g.choose(1).unwrap();
    }
    let (h, all) = g.track_record("hawk");
    let (d, all2) = g.track_record("dove");
    assert_eq!((all, all2), (7, 7), "the eighth is still open");
    assert_eq!(h + d, 7, "exactly one of them is right each time");
    assert_eq!(g.calls("hawk").iter().filter(|r| **r).count(), h as usize);
}

#[test]
fn a_straighter_minister_is_right_more_often() {
    let shifty = WORLD.replace(
        "id = \"hawk\"",
        "id = \"hawk\"\nhonesty = 10\nagenda = \"careerist\"",
    );
    let c = content_with(&shifty, DILEMMAS);
    let dove = (0..300).filter(|s| play(&c, *s, None).0 == 1).count();
    assert!((230..300).contains(&dove), "dove was right {dove} of 300");
    let even = (0..300)
        .filter(|s| play(&content(), *s, None).0 == 1)
        .count();
    assert!((120..180).contains(&even), "dove was right {even} of 300");
}

#[test]
fn only_someone_who_gave_an_account_can_be_believed() {
    let mut g = Game::new(content(), 1);
    assert_eq!(g.back(Some("owl")), Err(GameError::CannotBack));
    g.back(Some("hawk")).unwrap();
    assert_eq!(g.backing(), Some("hawk"));
    g.back(None).unwrap();
    assert_eq!(g.backing(), None);
}

#[test]
fn an_empty_seat_leaves_nothing_to_disagree_about() {
    let mut g = Game::new(content(), 1);
    g.back(Some("dove")).unwrap();
    g.state.resigned.push("hawk".into());
    assert!(g.accounts().is_empty());
    assert_eq!(g.backing(), None);
    g.choose(0).unwrap();
    assert!(g.state.conflicts.is_empty());
}

#[test]
fn replays_and_saves_keep_whom_you_believed() {
    let c = content();
    let mut g = Game::new(Arc::clone(&c), 9);
    g.back(Some("dove")).unwrap();
    g.choose(0).unwrap();
    g.back(Some("hawk")).unwrap();
    // Saved with a minister picked but the decision still open.
    let text = g.to_save().to_json();
    let save = SaveGame::from_json(&text).unwrap();
    let mut loaded = Game::from_save(Arc::clone(&c), save).unwrap();
    assert_eq!(loaded.backing(), Some("hawk"));
    for game in [&mut g, &mut loaded] {
        game.choose(1).unwrap();
        game.choose(1).unwrap();
    }
    let json = g.to_replay().unwrap().to_json();
    let again = Replay::from_json(&json).unwrap().run(c).unwrap();
    for other in [&again, &loaded] {
        assert_eq!(other.state.conflicts, g.state.conflicts);
        assert_eq!(other.state.values, g.state.values);
        assert_eq!(other.state.confidence, g.state.confidence);
    }
}

#[test]
fn the_validator_catches_broken_briefings() {
    let cases = [
        (
            DILEMMAS.replacen("advisor = \"dove\"\ntext", "advisor = \"hawk\"\ntext", 1),
            "exactly two accounts",
        ),
        (
            DILEMMAS.replacen("in_turns = 2", "in_turns = 0", 1),
            "in_turns must be",
        ),
        (
            DILEMMAS.replacen(
                "dove = { text = \"They go home.\", effects = { people = 1 } }",
                "",
                1,
            ),
            "one entry for each minister",
        ),
        (
            DILEMMAS.replacen("people = -10", "people = -4", 1),
            "same effects whoever is right",
        ),
        (
            DILEMMAS.replacen("people = -10", "nobody = -4", 1),
            "unknown meter 'nobody'",
        ),
        (
            DILEMMAS.replacen("truth = \"It was thousands.\"", "truth = \"\"", 1),
            "account truth from 'dove'",
        ),
    ];
    for (src, want) in cases {
        let issues = validate(&content_with(WORLD, &src));
        assert!(
            issues.iter().any(|i| i.message.contains(want)),
            "{want}: {issues:?}"
        );
    }
    let mute = WORLD.replace("text = \"You believe {minister}.\"", "");
    let issues = validate(&content_with(&mute, DILEMMAS));
    assert!(issues.iter().any(|i| i.message == "text is empty"));
}

/// `seed` with `ask` asked to put it in writing and `back` believed, played
/// until the truth is out.
fn play_written(c: &Arc<Content>, seed: u64, ask: &str, back: Option<&str>) -> Game {
    let mut g = Game::new(Arc::clone(c), seed);
    g.ask_in_writing(ask).unwrap();
    g.back(back).unwrap();
    g.choose(0).unwrap();
    g.choose(1).unwrap();
    g
}

/// Where the game's own random stream stands.
fn dice(g: &Game) -> serde_json::Value {
    let save: serde_json::Value = serde_json::from_str(&g.to_save().to_json()).unwrap();
    save["state"]["rng"].clone()
}

fn first_conflict(g: &Game) -> &sim::Conflict {
    &g.state.conflicts[0]
}

#[test]
fn true_accounts_are_signed_far_more_often_than_false_ones() {
    let signed_of_300 = |c: &Arc<Content>, truth: usize| {
        let mut asked = 0;
        let mut signed = 0;
        for seed in 0.. {
            let mut g = Game::new(Arc::clone(c), seed);
            let note = g.ask_in_writing("hawk").unwrap();
            assert_eq!(note, {
                let mut again = Game::new(Arc::clone(c), seed);
                again.ask_in_writing("hawk").unwrap()
            });
            let kind = if note.signed { "signs" } else { "hedges" };
            assert!(note.text.contains(kind), "{note:?}");
            if note.truth == truth {
                asked += 1;
                signed += usize::from(note.signed);
            }
            if asked == 300 {
                break;
            }
        }
        signed
    };
    let straight = content();
    let shifty = content_with(
        &WORLD.replace(
            "id = \"hawk\"",
            "id = \"hawk\"\nhonesty = 40\nagenda = \"plotter\"",
        ),
        DILEMMAS,
    );
    let right = signed_of_300(&straight, 0);
    let wrong = signed_of_300(&straight, 1);
    let plotter = signed_of_300(&shifty, 1);
    assert!((250..290).contains(&right), "right: {right} of 300");
    assert!((25..70).contains(&wrong), "wrong: {wrong} of 300");
    assert!((160..230).contains(&plotter), "plotter: {plotter} of 300");
}

#[test]
fn asking_costs_a_little_confidence_and_only_works_once() {
    let mut g = Game::new(content(), 1);
    assert!(g.can_ask_in_writing("hawk") && g.can_ask_in_writing("dove"));
    assert_eq!(g.ask_in_writing("owl"), Err(GameError::CannotAskInWriting));
    let before = g.state.confidence.clone();
    let rng = dice(&g);
    assert!(!rng.is_null());
    let note = g.ask_in_writing("hawk").unwrap();
    assert_eq!(g.note(), Some(&note));
    assert_eq!(g.confidence("hawk"), before["hawk"] - 2);
    assert_eq!(g.confidence("dove"), before["dove"]);
    assert_eq!(dice(&g), rng, "its own dice");
    let after = g.state.confidence.clone();
    for who in WHO {
        assert!(!g.can_ask_in_writing(who));
        assert_eq!(g.ask_in_writing(who), Err(GameError::CannotAskInWriting));
    }
    assert_eq!(g.state.confidence, after);
    // The next dilemma is a new question.
    g.choose(1).unwrap();
    assert_eq!(g.note(), None);
    assert!(g.can_ask_in_writing("dove"));
}

#[test]
fn a_signed_note_changes_the_news() {
    let c = content();
    let text = |g: &Game| {
        let e = g.state.log.iter().find(|e| e.origin.is_some()).unwrap();
        e.text.clone()
    };
    let mut seen = std::collections::BTreeSet::new();
    for seed in 0..100 {
        for back in [None, Some("hawk"), Some("dove")] {
            let g = play_written(&c, seed, "hawk", back);
            let k = first_conflict(&g);
            let signed = k.note.as_ref().unwrap().signed;
            let hawk_right = k.truth == 0;
            let (press, ending) = match (back, hawk_right, signed) {
                (None, ..) => (0, "minds."),
                (Some("hawk"), true, _) => (2, "You were ready, thanks to Hawk."),
                (Some("dove"), false, _) => (2, "You were ready, thanks to Dove."),
                // Their name is on it: -3 halves to -2.
                (Some("hawk"), false, true) => (-2, "Hawk signed it."),
                (Some("hawk"), false, false) => (-3, "You trusted Hawk."),
                (_, true, true) => (-5, "You trusted Dove. The note from Hawk is out."),
                (_, true, false) => (-3, "You trusted Dove."),
                _ => unreachable!(),
            };
            assert_eq!(g.value("press"), 50 + press, "{back:?} {k:?}");
            assert!(text(&g).ends_with(ending), "{ending}: {}", text(&g));
            seen.insert((back, hawk_right, signed));
        }
    }
    assert_eq!(seen.len(), 12, "every case came up");
}

#[test]
fn the_answer_stays_when_the_dilemma_is_put_off_or_loses_its_minister() {
    let world = format!("{WORLD}\n[defer]\ncost = {{ press = -1 }}\nin_turns = 1\n");
    let c = content_with(&world, &DILEMMAS.replace("once = false", "once = true"));
    let mut g = Game::new(Arc::clone(&c), 4);
    // The seat was empty when it reached the desk, so nothing was settled.
    g.state.facts.clear();
    let note = g.ask_in_writing("dove").unwrap();
    g.defer().unwrap();
    assert_eq!(g.state.current.as_deref(), Some("crowd"), "it came back");
    assert_eq!(g.note(), Some(&note));
    assert!(!g.can_ask_in_writing("hawk"), "still once per dilemma");
    assert_eq!(g.state.facts["crowd"].truth, note.truth);
    g.state.resigned.push("dove".into());
    assert_eq!(g.note(), None);
    g.state.resigned.clear();
    g.choose(1).unwrap();
    assert_eq!(first_conflict(&g).note, Some(note));
    assert!(g.state.notes.is_empty());
}

#[test]
fn replays_and_saves_keep_what_was_written() {
    let c = content();
    let mut g = Game::new(Arc::clone(&c), 9);
    g.ask_in_writing("dove").unwrap();
    let save = SaveGame::from_json(&g.to_save().to_json()).unwrap();
    let mut loaded = Game::from_save(Arc::clone(&c), save).unwrap();
    assert_eq!(loaded.note(), g.note());
    for game in [&mut g, &mut loaded] {
        game.back(Some("hawk")).unwrap();
        for _ in 0..3 {
            game.choose(1).unwrap();
        }
    }
    let json = g.to_replay().unwrap().to_json();
    let again = Replay::from_json(&json).unwrap().run(c).unwrap();
    for other in [&again, &loaded] {
        assert_eq!(other.state.conflicts, g.state.conflicts);
        assert_eq!(other.state.values, g.state.values);
        assert_eq!(other.state.confidence, g.state.confidence);
    }
}

#[test]
fn a_game_without_a_request_saves_nothing_about_it() {
    // So saves and replays from before #624 read the same as new ones.
    let mut g = Game::new(content(), 2);
    g.choose(0).unwrap();
    let save = g.to_save().to_json();
    assert!(!save.contains("\"notes\"") && !save.contains("\"note\""));
    assert!(!g.to_replay().unwrap().to_json().contains("\"write\""));
}

#[test]
fn the_validator_catches_broken_writing() {
    let from = |old: &str, new: &str| WORLD.replacen(old, new, 1);
    for (world, want) in [
        (from("lines.dove]", "lines.owl]"), "no lines for 'dove'"),
        (from("lines.dove]", "lines.owl]"), "unknown advisor 'owl'"),
        (from("[\"Hawk signs.\", ", "["), "lines.hawk.signs needs"),
        (from("Hawk hedges.", ""), "a line of 0 characters"),
        (from("Hawk hedges.", &"x".repeat(71)), "of 71 characters"),
        (from("true_signs = 0.9", "true_signs = 0.5"), "less often"),
        (from("true_signs = 0.9", "true_signs = 9"), "must be 0 to 1"),
        (from("{minister} signed it", "Signed"), "signed_wrong_text"),
        (from("{ press = -2 }", "{ press = 2 }"), "leaked_effects on"),
        (
            from("{ press = -2 }", "{ news = -2 }"),
            "unknown meter 'news'",
        ),
    ] {
        let issues = validate(&content_with(&world, DILEMMAS));
        assert!(
            issues.iter().any(|i| i.message.contains(want)),
            "{want}: {issues:?}"
        );
    }
}

/// [`DILEMMAS`] with two clues for each account.
fn clued() -> String {
    let clues = |who: &str| {
        format!(
            r#"
[[dilemma.briefings.accounts.clues]]
source = "paper"
text = "{who} in print."
noticed = "the {who} story"
[[dilemma.briefings.accounts.clues]]
source = "street"
text = "{who} in talk."
by = "Ann, baker"
noticed = "the {who} talk"
"#
        )
    };
    DILEMMAS
        .replace(
            "truth = \"It was a few hundred.\"",
            &format!("truth = \"It was a few hundred.\"{}", clues("hawk")),
        )
        .replace(
            "truth = \"It was thousands.\"",
            &format!("truth = \"It was thousands.\"{}", clues("dove")),
        )
}

const WHO: [&str; 2] = ["hawk", "dove"];

#[test]
fn clues_show_before_the_decision_and_match_the_truth() {
    let c = content_with(WORLD, &clued());
    assert!(
        validate(&c).iter().all(|i| i.severity != Severity::Error),
        "{:?}",
        validate(&c)
    );
    let mut seen = [0, 0];
    for seed in 0..40 {
        let mut g = Game::new(Arc::clone(&c), seed);
        // The first dilemma has no paper before it, but is in the chronicle.
        let mut clued: Vec<String> = g.state.log.iter().map(|e| e.text.clone()).collect();
        for turn in 0..5 {
            let who = WHO[g.state.facts["crowd"].truth];
            assert_eq!(
                clued,
                [
                    format!("In the papers: {who} in print."),
                    format!("Overheard: “{who} in talk.” (Ann, baker)"),
                ]
            );
            let r = g.choose(1).unwrap();
            let decided = &g.state.conflicts[turn];
            assert_eq!(WHO[decided.truth], who, "the clues told the truth");
            seen[decided.truth] += 1;
            let next = WHO[g.state.facts["crowd"].truth];
            let texts: Vec<_> = r.clues.iter().map(|c| c.text.as_str()).collect();
            assert_eq!(
                texts,
                [format!("{next} in print."), format!("{next} in talk.")]
            );
            assert_eq!(r.clues[0].source, ClueSource::Paper);
            let n = g.state.log.len();
            clued = g.state.log[n - 2..]
                .iter()
                .map(|e| e.text.clone())
                .collect();
        }
    }
    assert!(seen[0] > 50 && seen[1] > 50, "truths differ: {seen:?}");
}

#[test]
fn the_same_seed_has_the_same_truth_and_clues() {
    let c = content_with(WORLD, &clued());
    let run = |seed| {
        let mut g = Game::new(Arc::clone(&c), seed);
        let clues: Vec<_> = (0..6).map(|_| g.choose(0).unwrap().clues).collect();
        (clues, g.state.conflicts)
    };
    for seed in 0..10 {
        assert_eq!(run(seed), run(seed));
    }
}

#[test]
fn the_news_names_a_clue_you_could_have_noticed() {
    let c = content_with(WORLD, &clued());
    let (truth, g) = play(&c, 3, None);
    let e = g.state.log.iter().find(|e| e.origin.is_some()).unwrap();
    let want = format!("You could have seen the {} story.", WHO[truth]);
    assert!(e.text.ends_with(&want), "{}", e.text);
}

#[test]
fn the_facts_hold_when_a_dilemma_is_put_off_or_a_seat_changes() {
    let world = format!("{WORLD}\n[defer]\ncost = {{ press = -1 }}\nin_turns = 1\n");
    let c = content_with(&world, &clued().replace("once = false", "once = true"));
    for seed in 0..20 {
        let mut g = Game::new(Arc::clone(&c), seed);
        let truth = g.state.facts["crowd"].truth;
        let r = g.defer().unwrap();
        assert_eq!(g.state.current.as_deref(), Some("crowd"), "it came back");
        assert!(r.clues.is_empty(), "old news isn't printed twice");
        // Confidence weighs on the draw, but the draw is over.
        g.state.confidence.insert(WHO[truth].into(), 6);
        assert_eq!(g.state.facts["crowd"].truth, truth);
        g.choose(1).unwrap();
        assert_eq!(g.state.conflicts[0].truth, truth);
        assert!(g.state.facts.is_empty());
    }
}

#[test]
fn an_empty_seat_plants_no_clues_and_loses_the_ones_there() {
    let c = content_with(WORLD, &clued());
    let mut g = Game::new(Arc::clone(&c), 1);
    g.state.resigned.push("hawk".into());
    let r = g.choose(0).unwrap();
    assert!(g.state.conflicts.is_empty() && g.state.facts.is_empty());
    assert!(r.clues.is_empty());
    // Filled before you decide: they disagree after all, without clues.
    g.state.resigned.clear();
    g.choose(0).unwrap();
    assert!(!g.state.conflicts[0].clued);
    let r = g.choose(0).unwrap();
    assert!(!r.events[0].text.contains("could have seen"));
}

#[test]
fn the_validator_catches_broken_clues() {
    let good = clued();
    let from = |old: &str, new: &str| good.replacen(old, new, 1);
    for (src, want) in [
        (
            from("source = \"street\"", "source = \"paper\""),
            "different sources",
        ),
        (from("by = \"Ann, baker\"", ""), "needs `by`"),
        (from("hawk in print.", ""), "clue text for 'hawk'"),
        (from("the hawk story", "the story."), "no full stop"),
        (from("the hawk story", &"x".repeat(71)), "must be 1 to 70"),
    ] {
        let issues = validate(&content_with(WORLD, &src));
        assert!(
            issues.iter().any(|i| i.message.contains(want)),
            "{want}: {issues:?}"
        );
    }
    let mute = WORLD.replace("{clue}", "it");
    let issues = validate(&content_with(&mute, &good));
    assert!(issues.iter().any(|i| i.message.contains("clue_text")));
}

/// The real game: each dilemma with clues turns out both ways.
#[test]
fn the_real_dilemmas_differ_between_games() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let all = Content::load_dir(dir).unwrap();
    for id in ["border_incident", "port_strike", "protest_capital"] {
        // Alone, so it is on the desk in the first quarter.
        let mut c = all.clone();
        for d in &mut c.dilemmas {
            d.requires = Default::default();
            d.followup_only |= d.id != id;
        }
        let c = Arc::new(c);
        let mut truths = [0, 0];
        for seed in 0..60 {
            let g = Game::new(Arc::clone(&c), seed);
            truths[g.state.facts[id].truth] += 1;
            assert_eq!(g.state.log.len(), 2, "{id}: two clues");
        }
        assert!(truths[0] > 10 && truths[1] > 10, "{id}: {truths:?}");
    }
}
