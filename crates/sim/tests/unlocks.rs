//! Content that scenario wins unlock (#444): it stays out of a game started
//! without the win, and the game remembers what it was started with.

use sim::unlocks::Key;
use sim::validate::{Severity, validate};
use sim::{Content, Game, Reward, SaveGame, ScenarioResult, Unlocks};
use std::collections::BTreeSet;
use std::sync::Arc;

fn content() -> Content {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content");
    Content::load_dir(dir).expect("content loads")
}

fn key(s: &str) -> Key {
    Key::from(s.to_string())
}

/// Play to the end, sacking whenever that's allowed and taking the last
/// candidate in line. Returns who was seated.
fn play(g: &mut Game) -> BTreeSet<String> {
    let seats: Vec<String> = (g.content.world.advisors.iter())
        .map(|a| a.id.clone())
        .collect();
    let mut seated = BTreeSet::new();
    for step in 0..200 {
        if g.is_over() {
            break;
        }
        if g.forming_government().is_some() {
            g.form_government(g.default_government()).unwrap();
            continue;
        }
        let seat = &seats[(g.state.seed as usize + step) % seats.len()];
        if let Some(&(last, _)) = g.candidates(seat).last()
            && g.reshuffle_to(seat, Some(last)).is_ok()
        {
            seated.insert(g.successor(seat).unwrap().name.clone());
        }
        let opts = g.available_options();
        let pick = opts[(g.state.turn as usize * 5 + 1) % opts.len()].0;
        g.choose(pick).expect("valid choice");
    }
    seated
}

/// Everything that turned up over some games started with `unlocks`:
/// dilemmas and successors, each with the key it waits for.
fn turned_up(c: &Arc<Content>, unlocks: Option<Unlocks>) -> BTreeSet<Key> {
    let mut found = BTreeSet::new();
    for seed in 0..150 {
        let mut g = Game::with_unlocks(Arc::clone(c), seed, unlocks.clone());
        let seated = play(&mut g);
        let met = g.state.seen.keys().filter_map(|id| c.dilemma(id));
        found.extend(met.filter_map(|d| d.unlock.clone()));
        let all = c.world.advisors.iter().flat_map(|a| &a.successors);
        found.extend(
            all.filter(|s| seated.contains(&s.name))
                .filter_map(|s| s.unlock.clone()),
        );
    }
    found
}

#[test]
fn locked_content_never_appears_without_its_unlock() {
    let c = Arc::new(content());
    let every: BTreeSet<Key> = ["after_the_crash:gold", "caretaker", "the_border"]
        .map(key)
        .into();
    assert_eq!(turned_up(&c, Some(Unlocks::new())), BTreeSet::new());
    assert_eq!(turned_up(&c, None), every);
    for k in every {
        let only = BTreeSet::from([k]);
        assert_eq!(turned_up(&c, Some(only.clone())), only);
    }
}

#[test]
fn the_same_seed_and_unlocks_replay_identically() {
    let c = Arc::new(content());
    for unlocks in [
        None,
        Some(Unlocks::new()),
        Some(Unlocks::from([key("the_border"), key("caretaker")])),
    ] {
        for seed in 0..10 {
            let mut g = Game::with_unlocks(Arc::clone(&c), seed, unlocks.clone());
            play(&mut g);
            let state = serde_json::to_string(&g.state).unwrap();

            let text = g.to_replay().unwrap().to_json();
            let replay = sim::Replay::from_json(&text).unwrap();
            let again = replay.run(Arc::clone(&c)).unwrap();
            assert_eq!(serde_json::to_string(&again.state).unwrap(), state);

            let save = SaveGame::from_json(&g.to_save().to_json()).unwrap();
            let back = Game::from_save(Arc::clone(&c), save).unwrap();
            assert_eq!(back.state.unlocks, unlocks);
        }
    }
}

#[test]
fn wins_open_what_waits_for_them() {
    use ScenarioResult::{Failed, Gold, Met};
    let c = content();
    let after = |id: &'static str, r| c.unlocks(move |s| (s == id).then_some(r));
    assert_eq!(after("caretaker", Failed), Unlocks::new());
    assert_eq!(after("caretaker", Gold), [key("caretaker")].into());
    // Meeting the goal isn't enough for a gold reward.
    assert_eq!(after("after_the_crash", Met), Unlocks::new());
    let gold = key("after_the_crash:gold");
    assert_eq!(after("after_the_crash", Gold), [gold.clone()].into());

    let stohl = Reward::Minister {
        name: "Gerrit Stohl".into(),
    };
    assert_eq!(c.rewards(&gold), [stohl]);
    assert_eq!(c.rewards(&key("the_border")), [Reward::Dilemmas(4)]);
    assert_eq!(c.rewards(&key("after_the_crash")), []);
}

#[test]
fn the_validator_rejects_an_unlock_nobody_can_earn() {
    let errors = |change: &dyn Fn(&mut Content)| -> String {
        let mut c = content();
        change(&mut c);
        validate(&c)
            .into_iter()
            .filter(|i| i.severity == Severity::Error)
            .map(|i| format!("{}: {}\n", i.location, i.message))
            .collect()
    };
    let lock = |id: &'static str, k: &'static str| {
        move |c: &mut Content| {
            let d = c.dilemmas.iter_mut().find(|d| d.id == id).unwrap();
            d.unlock = Some(key(k));
        }
    };
    assert_eq!(errors(&|_| ()), "");
    assert!(errors(&lock("pass_war_grave", "nowhere")).contains("unknown scenario 'nowhere'"));
    assert!(errors(&lock("pass_war_grave", "fresh_mandate")).contains("no goal to beat"));
    assert!(errors(&lock("general_strike", "caretaker")).contains("can't be locked"));
    // A followup must wait for the same win as what leads to it.
    assert!(errors(&lock("pass_war_names", "caretaker")).contains("'pass_war_names' is locked"));
    let successor = |c: &mut Content| {
        let mut all = c.world.advisors.iter_mut().flat_map(|a| &mut a.successors);
        let s = all.find(|s| !s.party.is_empty()).unwrap();
        s.unlock = Some(key("caretaker"));
    };
    assert!(errors(&successor).contains("coalition minister can't be locked"));
}
