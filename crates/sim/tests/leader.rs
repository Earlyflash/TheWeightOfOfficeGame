//! The player's own leader (#103): names, pronouns and party change words,
//! never how a game plays.

use sim::legacy::{self, Voice};
use sim::validate::{Severity, validate};
use sim::{Content, Game, Leader, Pronouns, Replay, SaveGame};
use std::sync::Arc;

fn content() -> Content {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content");
    Content::load_dir(dir).expect("content loads")
}

fn leader() -> Leader {
    Leader {
        name: "Orla Ridley".into(),
        pronouns: Pronouns::She,
        age: 47,
        portrait: "leader_4".into(),
        party: "the Harbour Alliance".into(),
    }
}

fn step(g: &mut Game, i: usize) {
    if g.forming_government().is_some() {
        g.form_government(g.default_government()).unwrap();
        return;
    }
    let opts = g.available_options();
    g.choose(opts[i % opts.len()].0).unwrap();
}

fn play(content: &Arc<Content>, seed: u64) -> Game {
    let mut g = Game::new(Arc::clone(content), seed);
    let mut i = seed as usize;
    while !g.is_over() {
        step(&mut g, i);
        i += 1;
    }
    g
}

#[test]
fn a_leader_never_changes_how_a_game_plays() {
    let plain = Arc::new(content());
    let named = Arc::new(plain.with_leader(&leader()));
    assert_eq!(plain.version(), named.version());
    for seed in 0..30 {
        let (a, b) = (play(&plain, seed), play(&named, seed));
        assert_eq!(a.state.turn, b.state.turn);
        assert_eq!(a.state.values, b.state.values);
        assert_eq!(a.state.confidence, b.state.confidence);
        assert_eq!(a.state.flags, b.state.flags);
        assert_eq!(a.state.actions, b.state.actions);
        assert_eq!(a.state.press_goodwill, b.state.press_goodwill);
        let seats = |g: &Game| -> Vec<Vec<u32>> {
            let counts = g.state.elections.iter().filter_map(|e| e.count.as_ref());
            counts
                .map(|c| c.parties.iter().map(|p| p.seats).collect())
                .collect()
        };
        assert_eq!(seats(&a), seats(&b));
    }
}

#[test]
fn the_party_is_renamed_everywhere() {
    let c = content();
    let old = c.world.election.party.clone();
    let named = c.with_leader(&leader());
    assert_eq!(named.world.election.party, "Harbour Alliance");
    let text = serde_json::to_string(&named.dilemmas).unwrap();
    assert!(!text.contains(&old));
    assert!(text.contains("the Harbour Alliance's treasurer"));
    // The first game that lasts until an election.
    let named = Arc::new(named);
    let g = (0..50)
        .map(|seed| play(&named, seed))
        .find(|g| !g.state.elections.is_empty())
        .expect("some game reaches an election");
    let count = g.state.elections[0].count.as_ref().unwrap();
    assert_eq!(count.parties[0].name, "Harbour Alliance");
}

/// Texts still carrying the fixed party name would show the wrong one: only
/// dilemmas are reworded, so history and the papers use `{party}`.
#[test]
fn other_content_does_not_spell_out_the_party() {
    let c = content();
    let old = &c.world.election.party;
    for text in [
        serde_json::to_string(&c.history).unwrap(),
        serde_json::to_string(&c.voices).unwrap(),
        serde_json::to_string(&c.scenarios).unwrap(),
    ] {
        assert!(!text.contains(old));
    }
}

/// Rewording passes a dilemma through JSON, so nothing may be lost on the
/// way.
#[test]
fn every_dilemma_survives_rewording() {
    let c = content();
    let named = c.with_leader(&leader());
    for (a, b) in c.dilemmas.iter().zip(&named.dilemmas) {
        assert_eq!((&a.source, &a.image), (&b.source, &b.image));
        let json = serde_json::to_string(a).unwrap();
        let mut back: sim::Dilemma = serde_json::from_str(&json).unwrap();
        back.source.clone_from(&a.source);
        back.image.clone_from(&a.image);
        assert_eq!(format!("{a:?}"), format!("{back:?}"));
    }
}

#[test]
fn a_rivals_name_is_refused() {
    let c = content();
    let rival = c.world.election.parties[0].name.to_uppercase();
    assert!(c.is_rival(&rival));
    let named = c.with_leader(&Leader {
        party: rival,
        ..leader()
    });
    assert_eq!(named.world.election.party, c.world.election.party);
}

#[test]
fn papers_and_history_books_use_the_name_and_pronouns() {
    let named = Arc::new(content().with_leader(&leader()));
    let mut headlines = String::new();
    for seed in 0..10 {
        let mut g = Game::new(Arc::clone(&named), seed);
        for i in 0..8 {
            if g.is_over() || g.forming_government().is_some() {
                break;
            }
            let opts = g.available_options();
            let r = g.choose(opts[i % opts.len()].0).unwrap();
            for p in &r.papers {
                headlines.push_str(&format!("{}\n{}\n", p.headline, p.opening));
            }
        }
    }
    assert!(headlines.contains("President Ridley"));
    assert!(!headlines.contains('{'));

    for seed in 0..10 {
        let accounts = legacy::legacy(&play(&named, seed));
        let bio = &accounts[0];
        assert_eq!(bio.voice, Voice::Biographer);
        assert_eq!(bio.title, "The Weight She Carried");
        assert_eq!(bio.byline, "An admiring biography of President Ridley");
        let told = bio.paragraphs.join("\n");
        assert!(told.matches("President Ridley").count() <= 1);
        for a in &accounts {
            assert!(!a.paragraphs.join("").contains(['{', '}']));
        }
    }
    // Without a leader the books read as they always have.
    let bio = legacy::legacy(&play(&Arc::new(content()), 1)).remove(0);
    assert_eq!(bio.title, "The Weight They Carried");
    assert_eq!(bio.byline, "An admiring biography of the President");
}

#[test]
fn the_leader_is_saved_but_left_out_of_replays() {
    let c = Arc::new(content());
    let named = Arc::new(c.with_leader(&leader()));
    let mut g = Game::new(named, 5);
    for i in 0..6 {
        step(&mut g, i);
    }
    let save = SaveGame::from_json(&g.to_save().to_json()).unwrap();
    let resumed = Game::from_save(Arc::clone(&c), save).unwrap();
    assert_eq!(resumed.content.leader, g.content.leader);
    assert_eq!(resumed.content.world.election.party, "Harbour Alliance");
    assert_eq!(
        resumed.state.leader.as_ref().unwrap().party,
        "Harbour Alliance"
    );

    let replay = g.to_replay().unwrap().to_json();
    assert!(!replay.contains("Ridley") && !replay.contains("Harbour"));
    let again = Replay::from_json(&replay).unwrap().run(c).unwrap();
    assert_eq!(again.state.values, g.state.values);
}

#[test]
fn a_scenario_keeps_the_leader() {
    let c = content();
    let id = c.scenarios[0].id.clone();
    let both = c.with_scenario(&id).unwrap().with_leader(&leader());
    let g = Game::new(Arc::new(both), 2);
    let resumed = Game::from_save(Arc::new(c), g.to_save()).unwrap();
    assert_eq!(resumed.state.scenario.as_deref(), Some(id.as_str()));
    assert_eq!(resumed.content.leader, g.content.leader);
}

#[test]
fn bad_suggestions_are_reported() {
    let errors = |c: &Content| -> Vec<String> {
        validate(c)
            .into_iter()
            .filter(|i| i.severity == Severity::Error)
            .map(|i| i.message)
            .collect()
    };
    let good = content();
    assert_eq!(errors(&good), Vec::<String>::new());
    let mut bad = good.clone();
    bad.leader_choices.names.push("R2-D2 the Third".into());
    bad.leader_choices.parties.swap(0, 1);
    bad.leader_choices
        .parties
        .push(bad.world.election.parties[0].name.clone());
    bad.leader_choices.portraits.push("leader_99".into());
    bad.history.fragment[0].textbook.push_str(" {they'll}");
    let found = errors(&bad).join("\n");
    for want in [
        "odd characters",
        "the first must be",
        "a rival's name",
        "no art for 'leader_99'",
        "unknown placeholder",
    ] {
        assert!(found.contains(want), "{want}: {found}");
    }
}
