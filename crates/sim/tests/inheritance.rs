//! "The Calder you left" (#572): a finished career's country, carried into
//! a new one.

use sim::inheritance::{COUNTRY, Inheritance, PREFIX, inherited};
use sim::validate::{Severity, validate};
use sim::{Content, Ending, Game, Leader, Pronouns, Replay, SaveGame};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

fn content() -> Content {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content");
    Content::load_dir(dir).expect("content loads")
}

/// Play to the end with a varied policy.
fn finish(g: &mut Game) {
    while !g.is_over() {
        if g.forming_government().is_some() {
            g.form_government(g.default_government()).unwrap();
            continue;
        }
        let opts = g.available_options();
        let pick = opts[(g.state.turn as usize * 7 + g.state.seed as usize) % opts.len()].0;
        g.choose(pick).expect("valid choice");
    }
}

fn finished(c: &Arc<Content>, seed: u64) -> Game {
    let mut g = Game::new(Arc::clone(c), seed);
    finish(&mut g);
    g
}

fn left(values: &[(&str, i32)], carried: &[&str]) -> Inheritance {
    Inheritance {
        leader: None,
        ending: Ending::Retired { terms: 2 },
        values: values.iter().map(|(k, v)| (k.to_string(), *v)).collect(),
        carried: carried.iter().map(|f| f.to_string()).collect(),
        memoir: None,
    }
}

fn inherit(c: &Arc<Content>, seed: u64, i: Inheritance) -> Game {
    Game::inheriting(Arc::clone(c), seed, None, i).expect("plain content can inherit")
}

fn json(g: &Game) -> String {
    serde_json::to_string(&g.state).unwrap()
}

#[test]
fn only_a_finished_career_leaves_anything() {
    let c = Arc::new(content());
    assert!(Inheritance::of(&Game::new(Arc::clone(&c), 3)).is_none());
    let g = finished(&c, 3);
    let i = Inheritance::of(&g).unwrap();
    assert_eq!(Some(&i.ending), g.state.ending.as_ref());
    for m in c.meters() {
        assert_eq!(i.values[&m.id], g.value(&m.id), "{}", m.id);
    }
}

#[test]
fn the_same_inheritance_and_seed_give_the_same_game() {
    let c = Arc::new(content());
    for seed in 0..6 {
        let i = Inheritance::of(&finished(&c, seed)).unwrap();
        let mut a = inherit(&c, seed + 100, i.clone());
        let mut b = inherit(&c, seed + 100, i);
        finish(&mut a);
        finish(&mut b);
        assert_eq!(json(&a), json(&b), "seed {seed}");
    }
}

#[test]
fn starts_are_pulled_towards_normal_and_limited() {
    let c = Arc::new(content());
    let cfg = c.world.inheritance.clone().unwrap();
    let normal = c.meter("treasury").unwrap().start;
    let start = |v| inherit(&c, 1, left(&[("treasury", v)], &[])).value("treasury");
    assert_eq!(start(normal), normal);
    assert_eq!(start(normal + 10), normal + 10 * cfg.keep / 100);
    assert_eq!(start(normal - 10), normal - 10 * cfg.keep / 100);
    assert_eq!(start(100), normal + cfg.most);
    assert_eq!(start(0), normal - cfg.most);
    // Nonsense in a hand-edited file is no way around the limit.
    assert_eq!(start(i32::MAX), normal + cfg.most);
    assert_eq!(start(i32::MIN), normal - cfg.most);
    // A meter it says nothing about starts as usual, unknown ones are ignored.
    let g = inherit(&c, 1, left(&[("moon_base", 90)], &[]));
    assert!(c.meters().all(|m| g.value(&m.id) == m.start));
    assert!(!g.state.values.contains_key("moon_base"));
}

#[test]
fn only_listed_decisions_carry_over_and_under_their_own_flag() {
    let c = Arc::new(content());
    let mut g = Game::new(Arc::clone(&c), 5);
    // `castell_sacked` isn't on the list; the bank was made public, then lost.
    for f in ["oskel_dam", "castell_sacked", "bank_public", "bank_failed"] {
        g.state.flags.insert(f.into());
    }
    g.state.ending = Some(Ending::Retired { terms: 2 });
    let i = Inheritance::of(&g).unwrap();
    let expect: BTreeSet<String> = ["bank_failed", "oskel_dam"].map(String::from).into();
    assert_eq!(i.carried, expect);

    let mut next = inherit(&c, 6, i);
    assert_eq!(
        next.state.flags,
        (expect.iter().map(|f| inherited(f)))
            .chain([COUNTRY.to_string()])
            .collect()
    );
    let told: Vec<&str> = next
        .inherited_decisions()
        .iter()
        .map(|d| d.flag.as_str())
        .collect();
    assert_eq!(told, ["oskel_dam", "bank_failed"], "in the content's order");
    assert!(next.state.log[0].text.contains("4 years on"));

    // A third career still finds the dam there.
    next.state.ending = Some(Ending::Retired { terms: 2 });
    assert_eq!(Inheritance::of(&next).unwrap().carried, expect);
}

#[test]
fn a_settled_question_stays_off_the_desk() {
    let c = Arc::new(content());
    let seen = |i: Option<Inheritance>| {
        (0..60)
            .filter(|&seed| {
                let mut g = match &i {
                    Some(i) => inherit(&c, seed, i.clone()),
                    None => Game::new(Arc::clone(&c), seed),
                };
                finish(&mut g);
                g.state.seen.contains_key("housing_crisis")
            })
            .count()
    };
    assert!(seen(None) > 0);
    assert!(seen(Some(left(&[], &[]))) > 0);
    assert_eq!(seen(Some(left(&[], &["rent_controls"]))), 0);
}

#[test]
fn a_normal_game_knows_nothing_of_it() {
    let c = Arc::new(content());
    let mut without = content();
    without.world.inheritance = None;
    let without = Arc::new(without);
    for seed in 0..10 {
        let g = finished(&c, seed);
        assert!(!json(&g).contains("inherit"), "seed {seed}");
        assert_eq!(json(&g), json(&finished(&without, seed)), "seed {seed}");
        assert!(g.inherited_decisions().is_empty());
        assert!(!g.to_replay().unwrap().to_json().contains("inherit"));
    }
}

#[test]
fn scenarios_never_inherit() {
    let c = content();
    for sc in &c.scenarios {
        let sc = Arc::new(c.with_scenario(&sc.id).unwrap());
        assert!(Game::inheriting(Arc::clone(&sc), 1, None, left(&[], &[])).is_none());
        // Nor by way of a doctored replay.
        let mut r = Game::new(sc, 1).to_replay().unwrap();
        r.inheritance = Some(left(&[], &[]));
        assert!(r.start(Arc::new(c.clone())).is_err());
    }
}

#[test]
fn saves_and_replays_keep_it_and_replays_leave_the_name_out() {
    let plain = content();
    let leader = Leader {
        name: "Odile Quennell".into(),
        pronouns: Pronouns::She,
        age: 50,
        portrait: String::new(),
        party: "Lantern Party".into(),
    };
    let c = Arc::new(plain.with_leader(&leader));
    let plain = Arc::new(plain);
    for seed in 0..12 {
        let i = Inheritance::of(&finished(&c, seed)).unwrap();
        let first = i.leader.as_ref().unwrap();
        assert_eq!(
            (&*first.name, &*first.party),
            ("Odile Quennell", "Lantern Party")
        );
        let mut g = inherit(&plain, seed, i.clone());
        let save = SaveGame::from_json(&g.to_save().to_json()).unwrap();
        let mut loaded = Game::from_save(Arc::clone(&plain), save).unwrap();
        assert_eq!(loaded.state.inheritance.as_ref(), Some(&i));
        finish(&mut loaded);
        finish(&mut g);
        assert_eq!(json(&loaded), json(&g));

        let text = g.to_replay().unwrap().to_json();
        assert!(!text.contains("Quennell") && !text.contains("Lantern"));
        let again = Replay::from_json(&text).unwrap().run(Arc::clone(&plain));
        let again = again.expect("replays");
        // The name is all that's missing, there and in what was written.
        let mut nameless = i;
        nameless.leader = None;
        let mut g = inherit(&plain, seed, nameless);
        finish(&mut g);
        assert_eq!(json(&again), json(&g), "seed {seed}");
    }
}

fn leader(name: &str, party: &str) -> Leader {
    Leader {
        name: name.into(),
        pronouns: Pronouns::They,
        age: 50,
        portrait: String::new(),
        party: party.into(),
    }
}

/// Every word a game's content could show, and what it has shown so far.
fn words(g: &Game) -> String {
    let c = &g.content;
    let mut s = json(g) + g.handover_intro();
    s += &serde_json::to_string(&(&c.dilemmas, &c.press, &c.voices)).unwrap();
    s
}

#[test]
fn the_last_leader_is_named() {
    let c = Arc::new(content());
    let after = |last: Option<Leader>, now: &Arc<Content>| {
        let mut i = left(&[], &["oskel_dam"]);
        i.leader = last;
        inherit(now, 4, i)
    };
    let quennell = leader("Odile Quennell", "Lantern Party");
    let g = after(Some(quennell.clone()), &c);
    assert!(words(&g).contains("President Quennell"));
    assert!(words(&g).contains("Lantern Party"));
    // Resuming from the plain content writes them in again.
    let save = SaveGame::from_json(&g.to_save().to_json()).unwrap();
    let again = Game::from_save(Arc::clone(&c), save).unwrap();
    assert_eq!(words(&again), words(&g));

    let nobody = after(None, &c);
    assert!(words(&nobody).contains("the last President"));
    for g in [&g, &nobody] {
        let w = words(g).to_lowercase();
        assert!(!w.contains("{last_"), "a placeholder is left");
        assert!(g.meets(&g.content.dilemma("oskel_crack").unwrap().requires) || g.state.turn < 3);
    }
    // The same surname twice would read as one person.
    let now = Arc::new(c.with_leader(&leader("Ada Quennell", "Lantern Party")));
    let g = after(Some(quennell), &now);
    assert!(g.handover_intro().contains("the last President"));
}

#[test]
fn the_handover_file_knows_how_it_ended() {
    let c = Arc::new(content());
    let intro = |ending| {
        let mut i = left(&[], &[]);
        i.ending = ending;
        inherit(&c, 1, i).handover_intro().to_string()
    };
    let told: BTreeSet<String> = [
        Ending::Retired { terms: 2 },
        Ending::LostElection {
            term: 1,
            share: 30.0,
        },
        Ending::CabinetCollapse { resigned: vec![] },
    ]
    .into_iter()
    .map(intro)
    .collect();
    assert_eq!(told.len(), 3);
    let plain = Game::new(Arc::clone(&c), 1);
    let dossier = c.world.dossier.as_ref().unwrap();
    assert_eq!(plain.handover_intro(), dossier.intro);
}

#[test]
fn every_carried_decision_comes_back_up() {
    let c = content();
    let mut read = BTreeSet::new();
    for d in &c.dilemmas {
        let briefed = d.callbacks.iter().map(|cb| &cb.requires);
        for r in briefed.chain([&d.requires]) {
            read.extend(r.flags.iter().chain(&r.any_flags).cloned());
        }
    }
    for carry in &c.world.inheritance.as_ref().unwrap().carry {
        let flag = inherited(&carry.flag);
        assert!(read.contains(&flag), "nobody ever mentions {flag}");
    }
}

#[test]
fn an_inherited_decision_can_be_undone_for_good() {
    let c = Arc::new(content());
    let mut g = inherit(&c, 6, left(&[], &["conscription", "oskel_dam"]));
    let end = &c.dilemma("conscript_death").unwrap().options[0].set_flags;
    g.state.flags.extend(end.iter().cloned());
    g.state.ending = Some(Ending::Retired { terms: 2 });
    let next = Inheritance::of(&g).unwrap();
    assert_eq!(next.carried, ["oskel_dam".to_string()].into());
}

#[test]
fn old_decisions_come_back_only_to_an_heir() {
    let c = Arc::new(content());
    let ours: Vec<&str> = (c.dilemmas.iter())
        .filter(|d| d.requires.needs_inheritance())
        .map(|d| d.id.as_str())
        .collect();
    assert!(ours.len() >= 8);
    let gated: BTreeSet<usize> = (c.voices.line.iter().enumerate())
        .filter(|(_, l)| !l.requires.is_empty())
        .map(|(i, _)| i)
        .collect();
    let mut met = [0, 0];
    let mut heard = [0, 0];
    for seed in 0..30 {
        let heir = inherit(&c, seed, left(&[], &["velorum_built", "bank_failed"]));
        for (k, mut g) in [Game::new(Arc::clone(&c), seed), heir]
            .into_iter()
            .enumerate()
        {
            while !g.is_over() {
                if g.forming_government().is_some() {
                    g.form_government(g.default_government()).unwrap();
                    continue;
                }
                let r = g.choose(g.available_options()[0].0).unwrap();
                heard[k] += r.voices.iter().filter(|h| gated.contains(&h.line)).count();
            }
            met[k] += (ours.iter())
                .filter(|id| g.state.seen.contains_key(**id))
                .count();
        }
    }
    assert_eq!((met[0], heard[0]), (0, 0));
    assert!(met[1] > 0 && heard[1] > 0, "{met:?} {heard:?}");
}

#[test]
fn the_validator_checks_the_block() {
    let errors = |change: &dyn Fn(&mut Content)| -> Vec<String> {
        let mut c = content();
        change(&mut c);
        validate(&c)
            .into_iter()
            .filter(|i| i.severity == Severity::Error)
            .map(|i| i.message)
            .collect()
    };
    let cfg = |c: &mut Content, f: &dyn Fn(&mut sim::inheritance::InheritanceConfig)| {
        f(c.world.inheritance.as_mut().unwrap())
    };
    let has = |e: Vec<String>, what: &str| {
        assert!(e.iter().any(|m| m.contains(what)), "no '{what}' in {e:?}")
    };
    assert!(errors(&|_| {}).is_empty());
    has(errors(&|c| cfg(c, &|i| i.years = 0)), "years");
    has(errors(&|c| cfg(c, &|i| i.keep = 101)), "keep 101");
    has(errors(&|c| cfg(c, &|i| i.most = -1)), "negative");
    has(errors(&|c| cfg(c, &|i| i.most = 40)), "in danger");
    has(errors(&|c| cfg(c, &|i| i.intro.clear())), "intro");
    has(
        errors(&|c| cfg(c, &|i| i.handover.fell.clear())),
        "handover fell",
    );
    // Only an heir has a last leader to name.
    has(
        errors(&|c| c.dilemmas[0].text += "{last_leader}"),
        "names the last leader",
    );
    has(
        errors(&|c| c.voices.line[0].text += "{last_leader}"),
        "names the last leader",
    );
    has(
        errors(&|c| {
            let d = c.dilemmas.iter_mut().find(|d| d.id == "oskel_crack");
            d.unwrap().text += "{last_name}";
        }),
        "unknown placeholder",
    );
    has(
        errors(&|c| cfg(c, &|i| i.carry[0].text.clear())),
        "needs a text",
    );
    has(
        errors(&|c| cfg(c, &|i| i.carry[0].flag = "no_such_law".into())),
        "nothing sets flag 'no_such_law'",
    );
    has(
        errors(&|c| cfg(c, &|i| i.carry[1] = i.carry[0].clone())),
        "twice",
    );
    has(
        errors(&|c| {
            c.dilemmas[0].options[0]
                .set_flags
                .push(format!("{PREFIX}x"))
        }),
        "only an inheritance",
    );
    // Carrying a decision nothing reads is a dangling one.
    let mut c = content();
    let mut extra = c.world.inheritance.as_ref().unwrap().carry[0].clone();
    extra.flag = "castell_sacked".into();
    c.world.inheritance.as_mut().unwrap().carry.push(extra);
    assert!(
        validate(&c)
            .iter()
            .any(|i| i.location.contains("inherited_castell_sacked"))
    );
}

#[test]
fn careers_can_be_chained_by_the_bots() {
    use sim::balance::{Policy, run_chain};
    let c = Arc::new(content());
    let run = || run_chain(Arc::clone(&c), Policy::Greedy, 24, 1, None).unwrap();
    let r = run();
    assert_eq!((r.bad.runs, r.average.runs, r.good.runs), (8, 8, 8));
    let wins: BTreeMap<_, _> = [("a", r.bad.win_rate), ("b", r.good.win_rate)].into();
    let again = run();
    assert_eq!(
        wins,
        [("a", again.bad.win_rate), ("b", again.good.win_rate)].into()
    );
    let sc = Arc::new(c.with_scenario("fresh_mandate").unwrap());
    assert!(run_chain(sc, Policy::Greedy, 24, 1, None).is_none());
}
