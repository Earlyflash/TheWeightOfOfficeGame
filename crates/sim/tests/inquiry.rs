//! Under oath (#726): one inquiry in the second term, about a decision of
//! yours, with evidence that is settled when it opens.

use sim::classified::{SOURCE_BURNED, secret_flag};
use sim::inquiry::{Finding, Inquiry, InquiryRun, Proof, Reply, Topic};
use sim::validate::{Severity, validate};
use sim::{Content, Game, Replay, SaveGame};
use std::sync::{Arc, LazyLock};

const WORLD: &str = r#"
[game]
title = "Test"
country = "Testland"
turns_per_term = 8
terms = 2

[briefings]
max_skew = 0.0
[briefings.backing]
text = "You believe {minister}."
right_text = "Right."
wrong_text = "Wrong."
[briefings.writing]
true_signs = 1.0
false_signs = 0.0
false_most = 0.5
signed_wrong_text = "{minister} signed it."
leaked_text = "{minister}'s note is out."
[briefings.writing.lines.hawk]
signs = ["Signs.", "Signs twice."]
hedges = ["Hedges.", "Hedges twice."]
[briefings.writing.lines.dove]
signs = ["Signs.", "Signs twice."]
hedges = ["Hedges.", "Hedges twice."]
[briefings.writing.lines.judge]
signs = ["Signs.", "Signs twice."]
hedges = ["Hedges.", "Hedges twice."]

[cabinet]
resign_below = 0
overruled = 0

[[stats]]
id = "press"
name = "Press"
start = 50
fail_below = 10
fail_text = "Nobody prints you."

[[factions]]
id = "people"
name = "People"
start = 80
weight = 1.0

[[advisors]]
id = "hawk"
name = "Hawk"
role = "Minister of War"
honesty = 100
[[advisors.successors]]
name = "Falcon"
bio = "Next."

[[advisors]]
id = "dove"
name = "Dove"
role = "Minister of Peace"
honesty = 100

[[advisors]]
id = "judge"
name = "Judge"
role = "Minister of Justice"
honesty = 100
"#;

/// `dull` fills the evenings; the other two are put on the desk by hand.
const DILEMMAS: &str = r#"
[[dilemma]]
id = "dull"
title = "Dull"
text = "Nothing much."
once = false
[[dilemma.options]]
label = "Yes"
outcome = "Done."
effects = { people = 0 }
[[dilemma.options]]
label = "No"
outcome = "Done."
effects = { people = 0 }

[[dilemma]]
id = "crowd"
title = "The Crowd"
text = "How many are there?"
followup_only = true
[dilemma.briefings]
in_turns = 1
[[dilemma.briefings.accounts]]
advisor = "hawk"
text = "A few."
truth = "It was a few."
[[dilemma.briefings.accounts]]
advisor = "dove"
text = "Thousands."
truth = "It was thousands."
[[dilemma.options]]
label = "Clear them"
outcome = "Cleared."
[dilemma.options.if_right]
hawk = { text = "Fine.", effects = { people = -1 } }
dove = { text = "Not fine.", effects = { people = -2 } }
[[dilemma.options]]
label = "Leave them"
outcome = "Left."
[dilemma.options.if_right]
hawk = { text = "Hm.", effects = { people = -2 } }
dove = { text = "Good.", effects = { people = -1 } }

[[dilemma]]
id = "ships"
title = "The Ships"
text = "The grain is bad."
followup_only = true
[dilemma.classified]
reason = "It would give a friend away."
public = "Ships."
hush = ["grain"]
comes_out = { in_turns = 2, chance = 0.5 }
revealed = "It was the grain."
[[dilemma.options]]
label = "Turn them away"
outcome = "Gone."
[dilemma.options.unexplained]
text = "Why?"
effects = { people = -1 }
why = { people = "Why?" }
[dilemma.options.comes_out]
text = "Ah."
effects = { people = 1 }
[[dilemma.options]]
label = "Tell everyone"
outcome = "Told."
tells = true
"#;

/// The rules the game ships, asking about the test's own two dilemmas.
fn rules(chance: f32) -> Inquiry {
    let mut cfg = shipped().world.inquiry;
    cfg.enabled = true;
    cfg.from_turn = 2;
    cfg.chance = chance;
    cfg.counsel.minister = "judge".into();
    let people = |fx: &mut sim::content::Effects, why: &mut sim::content::Reasons| {
        fx.retain(|k, _| k == "press");
        why.retain(|k, _| k == "press");
    };
    for f in [
        &mut cfg.findings.candid,
        &mut cfg.findings.evasive,
        &mut cfg.findings.misled,
    ] {
        people(&mut f.effects, &mut f.why);
    }
    people(&mut cfg.proved.effects, &mut cfg.proved.why);
    people(&mut cfg.truth.effects, &mut cfg.truth.why);
    people(&mut cfg.dont_recall.effects, &mut cfg.dont_recall.why);
    let text = |id: &str, kind: &str, weight: u32| {
        let q = r#"{ text = "Well?", truth = "So.", half_truth = "Partly.", dont_recall = "No." }"#;
        toml::from_str(&format!(
            "dilemma = '{id}'\nkind = '{kind}'\nweight = {weight}\ntold = {q}\nknew = {q}\nwhy = {q}"
        ))
        .unwrap()
    };
    cfg.decision = vec![
        text("crowd", "disputed", 5),
        text("ships", "secret", 7),
        text("crowd", "signed", 3),
    ];
    cfg
}

fn shipped() -> Content {
    static LOADED: LazyLock<Content> = LazyLock::new(|| {
        Content::load_dir(sim::find_content_dir().expect("content dir")).expect("content loads")
    });
    LOADED.clone()
}

fn content(chance: f32) -> Arc<Content> {
    let mut c = Content::from_strs(WORLD, &[DILEMMAS]).unwrap();
    c.world.inquiry = rules(chance);
    Arc::new(c.with_inquiry(true))
}

/// Put `id` on the desk.
fn desk(g: &mut Game, id: &str) {
    g.state.current = Some(id.into());
    g.state.evening.clear();
}

/// Play dull evenings until the inquiry sits, or to turn `until`.
fn wait(g: &mut Game, until: u32) {
    while !g.is_over() && g.state.turn < until && g.hearing().is_none() {
        g.choose(0).unwrap();
    }
}

/// A game that took "Clear them" believing the wrong account, then waited.
fn misjudged(c: &Arc<Content>, seed: u64) -> Game {
    let mut g = Game::new(Arc::clone(c), seed);
    desk(&mut g, "crowd");
    // Try one, and if it was right start again with the other.
    g.back(Some("hawk")).unwrap();
    g.choose(0).unwrap();
    if g.state.conflicts[0].truth == 0 {
        g = Game::new(Arc::clone(c), seed);
        desk(&mut g, "crowd");
        g.back(Some("dove")).unwrap();
        g.choose(0).unwrap();
    }
    g
}

/// A game that kept the ships' secret.
fn secretive(c: &Arc<Content>, seed: u64) -> Game {
    let mut g = Game::new(Arc::clone(c), seed);
    desk(&mut g, "ships");
    g.choose(0).unwrap();
    g
}

fn run(g: &Game) -> &InquiryRun {
    g.state.inquiry.as_ref().expect("an inquiry")
}

fn answer(g: &mut Game, replies: [Reply; 3]) {
    for r in replies {
        g.testify(r).unwrap();
    }
    assert!(g.hearing().is_none() && g.testify(Reply::Truth).is_err());
}

fn rng(g: &Game) -> serde_json::Value {
    serde_json::to_value(&g.state).unwrap()["rng"].clone()
}

use Reply::{DontRecall, HalfTruth, Truth};

#[test]
fn the_test_content_is_valid_but_for_its_dullness() {
    let bad: Vec<_> = (validate(&content(0.5)).into_iter())
        .filter(|i| i.severity == Severity::Error && i.location.starts_with("inquiry"))
        .collect();
    assert!(bad.is_empty(), "{bad:#?}");
}

#[test]
fn it_asks_about_an_account_you_wrongly_backed() {
    let c = content(0.0);
    let mut g = misjudged(&c, 1);
    wait(&mut g, 16);
    assert_eq!((g.term(), g.turn_in_term()), (2, 2));
    let h = g.hearing().unwrap();
    assert_eq!((h.topic, h.number), (Topic::Told, 1));
    assert_eq!(h.origin.title, "The Crowd");
    assert_eq!(run(&g).minister, g.state.conflicts[0].backed_name);
    assert!(g.question().is_none());
}

#[test]
fn it_asks_about_a_secret_first_when_that_weighs_more() {
    let c = content(0.0);
    let mut g = misjudged(&c, 1);
    desk(&mut g, "ships");
    g.choose(0).unwrap();
    wait(&mut g, 16);
    assert_eq!(run(&g).origin.dilemma, "ships");
}

#[test]
fn it_asks_about_advice_in_writing_and_the_note_proves_you_wrong() {
    let c = content(0.0);
    let (mut signed, mut hedged) = (0, 0);
    for seed in 0..12 {
        let mut g = Game::new(Arc::clone(&c), seed);
        desk(&mut g, "crowd");
        // Nobody is believed, so only a signed note can qualify.
        let note = g.ask_in_writing("hawk").unwrap();
        g.choose(0).unwrap();
        wait(&mut g, 16);
        if !note.signed {
            hedged += 1;
            assert!(g.state.inquiry.is_none());
            continue;
        }
        signed += 1;
        assert_eq!(run(&g).minister, "Hawk");
        assert_eq!(run(&g).holds, [Some(Proof::Note), Some(Proof::Note), None]);
        let before = g.value("press");
        let t = g.testify(HalfTruth).unwrap();
        assert_eq!(t.given.proved, Some(Proof::Note));
        assert!(t.chair.contains("Hawk") && !t.chair.contains('{'));
        assert_eq!(g.testimony(&t.given).unwrap(), "Partly.");
        let e = g.evidence_shown(&t.given).unwrap();
        assert_eq!(e.minister, Some(("Hawk".into(), "hawk".into())));
        assert_eq!((e.proof, e.text.as_str()), (Proof::Note, "A few."));
        assert!(g.value("press") < before && !t.consequences[0].why.is_empty());
    }
    assert!(signed > 0 && hedged > 0);
}

#[test]
fn nothing_to_ask_about_means_no_inquiry() {
    let c = content(0.5);
    // Nothing of note; the right account; a secret told at once.
    let mut games = vec![Game::new(Arc::clone(&c), 1)];
    let mut right = Game::new(Arc::clone(&c), 1);
    let wrong = misjudged(&c, 1).state.conflicts[0].backed.unwrap();
    desk(&mut right, "crowd");
    right.back(Some(["dove", "hawk"][wrong])).unwrap();
    right.choose(0).unwrap();
    assert!(right.state.conflicts[0].backed == Some(right.state.conflicts[0].truth));
    let mut told = Game::new(Arc::clone(&c), 1);
    desk(&mut told, "ships");
    told.choose(1).unwrap();
    games.extend([right, told]);
    for mut g in games {
        wait(&mut g, 16);
        assert!(g.is_over() && g.state.inquiry.is_none());
    }
}

#[test]
fn it_never_opens_switched_off_or_too_late_to_report() {
    let c = Content::from_strs(WORLD, &[DILEMMAS]).unwrap();
    let mut off = c.clone();
    off.world.inquiry = rules(0.5);
    let mut late = off.clone();
    late.world.inquiry.from_turn = 7; // of 8, and it reports two later
    for c in [off.with_inquiry(false), late.with_inquiry(true)] {
        let mut g = secretive(&Arc::new(c), 1);
        wait(&mut g, 16);
        assert!(g.is_over() && g.state.inquiry.is_none());
        assert!(!serde_json::to_string(&g.state).unwrap().contains("inquiry"));
    }
}

#[test]
fn a_secret_that_is_out_and_a_minister_who_left_are_evidence() {
    let c = content(0.0);
    let (mut out, mut kept) = (0, 0);
    for seed in 0..12 {
        let mut g = secretive(&c, seed);
        wait(&mut g, 16);
        let known = g.state.kept[0].out.then_some(Proof::Out);
        assert_eq!(run(&g).holds, [None, known, known]);
        *(if known.is_some() { &mut out } else { &mut kept }) += 1;
    }
    assert!(out > 0 && kept > 0);

    let mut g = misjudged(&c, 1);
    // Hawk resigns, and Falcon takes the seat.
    g.state.resigned.push("hawk".into());
    g.state.appointed.insert("hawk".into(), 1);
    assert_eq!(g.minister_name("hawk"), "Falcon");
    wait(&mut g, 16);
    let w = Some(Proof::Witness);
    assert_eq!(run(&g).holds, [w, None, w]);
    // Sacking the other one now changes nothing: it is settled.
    let before = run(&g).clone();
    g.state.resigned.push("dove".into());
    assert_eq!(run(&g), &before);
    let t = g.testify(HalfTruth).unwrap();
    assert!(t.chair.contains("Hawk"));
    // Their own account, under their own face, whoever sits there now.
    let e = g.evidence_shown(&t.given).unwrap();
    assert_eq!(e.minister, Some(("Hawk".into(), "hawk".into())));
    assert_eq!((e.proof, e.text.as_str()), (Proof::Witness, "A few."));
    let t = g.testify(HalfTruth).unwrap();
    assert_eq!(t.given.proved, None);
    assert_eq!(g.evidence_shown(&t.given), None);
}

#[test]
fn otherwise_a_chance_decides_and_the_games_own_stream_never_moves() {
    let mut found = 0;
    let c = content(0.4);
    let mut off = Content::from_strs(WORLD, &[DILEMMAS]).unwrap();
    off.world.inquiry = rules(0.4);
    let off = Arc::new(off.with_inquiry(false));
    for seed in 0..100 {
        let mut g = misjudged(&c, seed);
        wait(&mut g, 16);
        assert!(
            run(&g)
                .holds
                .iter()
                .all(|p| p.is_none_or(|p| p == Proof::Record))
        );
        found += run(&g).holds.iter().flatten().count();
        // The same seed gives the same inquiry, whatever you answer.
        let mut again = misjudged(&c, seed);
        wait(&mut again, 16);
        assert_eq!(run(&again), run(&g));
        let before = rng(&g);
        answer(&mut g, [HalfTruth, Truth, DontRecall]);
        assert_eq!(rng(&g), before);
        // Nor does the switch.
        let mut off = misjudged(&off, seed);
        while off.state.turn < g.state.turn {
            off.choose(0).unwrap();
        }
        assert_eq!(rng(&off), before);
    }
    assert!((90..150).contains(&found), "{found} of 300 at 0.4");
}

/// The finding after `replies`, and the game two turns later.
fn report(chance: f32, replies: &[Reply]) -> (Option<Finding>, Game) {
    let mut g = misjudged(&content(chance), 1);
    wait(&mut g, 16);
    for r in replies {
        g.testify(*r).unwrap();
    }
    g.choose(0).unwrap();
    assert_eq!(run(&g).finding, None, "too early");
    let r = g.choose(0).unwrap();
    let finding = run(&g).finding;
    if let Some(f) = finding {
        let def = g.content.world.inquiry.finding(f);
        let text = def.text.trim().replace("{decision}", "The Crowd");
        let news = r.events.iter().find(|e| e.text == text).expect("news");
        assert_eq!(news.changes, def.effects);
        let (found, entry) = g.inquiry_found(&r.events).expect("found");
        assert!(found == f && std::ptr::eq(entry, news));
        assert_eq!(news.origin.as_ref().unwrap().dilemma, "crowd");
        assert!(g.state.flags.contains(f.flag()));
    }
    let oaths = g.state.flags.iter().filter(|f| f.starts_with("oath_"));
    assert_eq!(oaths.count(), usize::from(finding.is_some()));
    (finding, g)
}

#[test]
fn two_turns_later_it_finds_one_of_three_things() {
    let find = |chance, replies: &[Reply]| report(chance, replies).0;
    use Finding::{Candid, Evasive, Misled};
    assert_eq!(find(1.0, &[Truth; 3]), Some(Candid));
    assert_eq!(find(0.0, &[Truth, HalfTruth, Truth]), Some(Candid));
    assert_eq!(find(0.0, &[HalfTruth; 3]), Some(Evasive));
    assert_eq!(find(1.0, &[DontRecall, DontRecall, Truth]), Some(Evasive));
    assert_eq!(find(1.0, &[Truth, Truth, HalfTruth]), Some(Misled));
    // Walking out after one answer, and never turning up at all.
    assert_eq!(find(1.0, &[Truth]), Some(Evasive));
    assert_eq!(find(1.0, &[]), None);
}

#[test]
fn not_recalling_costs_more_each_time_and_an_unproved_half_truth_nothing() {
    let mut g = misjudged(&content(0.0), 1);
    wait(&mut g, 16);
    let mut press = vec![g.value("press")];
    for _ in 0..3 {
        g.testify(DontRecall).unwrap();
        press.push(g.value("press"));
    }
    let fell: Vec<i32> = press.windows(2).map(|w| w[0] - w[1]).collect();
    assert_eq!(fell, [fell[0], 2 * fell[0], 3 * fell[0]]);
    assert!(fell[0] > 0);
    let mut g = misjudged(&content(0.0), 1);
    wait(&mut g, 16);
    assert!(g.testify(HalfTruth).unwrap().consequences.is_empty());
}

#[test]
fn the_truth_about_a_secret_tells_it_and_burns_the_source() {
    for (burns, seed) in [(true, 0), (false, 0), (true, 1), (true, 2), (true, 3)] {
        let mut c = Arc::unwrap_or_clone(content(0.0));
        let ships = c.dilemmas.iter_mut().find(|d| d.id == "ships").unwrap();
        ships.classified.as_mut().unwrap().burns_source = burns;
        let mut g = secretive(&Arc::new(c), seed);
        wait(&mut g, 16);
        let out = g.state.kept[0].out;
        assert!(!g.testify(HalfTruth).unwrap().revealed);
        assert_eq!(g.state.flags.contains(&secret_flag("ships")), !out);
        assert_eq!(g.testify(Truth).unwrap().revealed, !out);
        assert!(g.state.kept[0].out && !g.state.flags.contains(&secret_flag("ships")));
        assert_eq!(g.state.flags.contains(SOURCE_BURNED), burns && !out);
        assert!(!g.testify(Truth).unwrap().revealed);
    }
}

#[test]
fn it_never_ends_a_game() {
    for replies in [[DontRecall; 3], [HalfTruth; 3]] {
        let mut g = misjudged(&content(1.0), 1);
        wait(&mut g, 16);
        g.state.values.insert("press".into(), 12);
        answer(&mut g, replies);
        assert_eq!(g.value("press"), 11, "one above its fail line");
        g.choose(0).unwrap();
        g.choose(0).unwrap();
        assert!(run(&g).finding.is_some() && !g.is_over());
        assert_eq!(g.value("press"), 11);
    }
}

#[test]
fn the_justice_minister_says_what_they_think_it_has() {
    let says = |honesty: i32, slant: &str, chance: f32| {
        let mut c = Arc::unwrap_or_clone(content(chance));
        let judge = c
            .world
            .advisors
            .iter_mut()
            .find(|a| a.id == "judge")
            .unwrap();
        judge.honesty = honesty;
        judge.slant = serde_json::from_value(slant.into()).unwrap();
        // A seat that always bends as far as it can.
        c.world.briefings.loyalist = 1.0;
        c.world.briefings.plotter = 1.0;
        let mut g = misjudged(&Arc::new(c), 1);
        wait(&mut g, 16);
        assert!(!g.hearing().unwrap().counsel.unwrap().1.contains('{'));
        run(&g).counsel.clone().unwrap().1
    };
    let found = Some(Proof::Record);
    assert_eq!(says(100, "rosy", 1.0), found);
    assert_eq!(says(100, "gloomy", 0.0), None);
    assert_eq!(says(0, "rosy", 1.0), None);
    let mut g = misjudged(&content(1.0), 1);
    g.state.resigned.push("judge".into());
    wait(&mut g, 16);
    assert!(g.hearing().unwrap().counsel.is_none());
}

#[test]
fn saves_and_replays_keep_every_answer() {
    let c = content(0.4);
    // Put the ships on the desk the way the game itself would.
    let mut with = Arc::unwrap_or_clone(Arc::clone(&c));
    with.dilemmas[0].options[0].followup = Some("ships".into());
    with.dilemmas[0].options[0].followup_in = 1;
    let c = Arc::new(with);
    let mut g = Game::new(Arc::clone(&c), 3);
    while g.hearing().is_none() {
        g.choose(0).unwrap();
    }
    g.testify(HalfTruth).unwrap();
    let text = g.to_save().to_json();
    let mut g = Game::from_save(Arc::clone(&c), SaveGame::from_json(&text).unwrap()).unwrap();
    assert_eq!(g.hearing().unwrap().topic, Topic::Knew);
    g.testify(Truth).unwrap();
    g.testify(DontRecall).unwrap();
    while !g.is_over() {
        g.choose(0).unwrap();
    }
    let replay = Replay::from_json(&g.to_replay().unwrap().to_json()).unwrap();
    let again = replay.run(Arc::clone(&c)).unwrap();
    let state = |g: &Game| serde_json::to_value(&g.state).unwrap();
    assert_eq!(state(&again), state(&g));
    assert!(run(&again).finding.is_some());
    // A replay that answers something else first doesn't fit.
    let mut wrong = replay.clone();
    let at = |a: &sim::Action| matches!(a, sim::Action::Testify { .. });
    let first = wrong.actions.iter().position(at).unwrap();
    wrong.actions.remove(first);
    assert!(wrong.run(c).is_err());
}

/// Every way to answer, in order.
fn plans() -> Vec<[Reply; 3]> {
    let all = Reply::ALL;
    (0..27)
        .map(|i| [all[i / 9], all[i / 3 % 3], all[i % 3]])
        .collect()
}

#[test]
fn honesty_is_worth_it() {
    // With the rules as shipped, over many games with and without evidence
    // beyond the chance: what each plan does to the press and the voters.
    let cfg = shipped().world.inquiry;
    let sum = |fx: &sim::content::Effects| fx.values().sum::<i32>();
    let mut total = [0; 27];
    let mut games = 0;
    let c = content(cfg.chance);
    for seed in 0..150 {
        for secret in [false, true] {
            let mut g = match secret {
                true => secretive(&c, seed),
                false => misjudged(&c, seed),
            };
            wait(&mut g, 16);
            games += 1;
            for (n, plan) in plans().iter().enumerate() {
                let mut given = Vec::new();
                for (t, r) in Topic::ALL.into_iter().zip(plan) {
                    let proved = run(&g).holds[t as usize].filter(|_| *r == HalfTruth);
                    let proof = proved.is_some();
                    given.push(sim::inquiry::Given {
                        topic: t,
                        reply: *r,
                        proved,
                    });
                    let same = given.iter().filter(|x| x.reply == *r).count() as i32;
                    total[n] += match r {
                        HalfTruth if proof => sum(&cfg.proved.effects),
                        DontRecall => same * sum(&cfg.dont_recall.effects),
                        r => sum(&cfg.reply(*r).effects),
                    };
                }
                total[n] += sum(&cfg.finding(Finding::of(&given)).effects);
            }
        }
    }
    let honest = total[0] as f64 / games as f64;
    let best = *total.iter().max().unwrap() as f64 / games as f64;
    assert!(best - honest <= 1.5, "honest {honest:.2}, best {best:.2}");
    assert!(honest > 0.0, "{honest:.2}");
}

#[test]
fn bots_play_through_it() {
    use sim::balance::{Policy, run};
    let mut c = shipped().with_inquiry(true);
    c.world.inquiry.from_turn = 2;
    for policy in [Policy::Random, Policy::Greedy] {
        assert_eq!(run(Arc::new(c.clone()), policy, 8, 1).runs, 8);
    }
}

#[test]
fn the_validator_catches_what_would_break_it() {
    let broken = |change: &dyn Fn(&mut Inquiry), says: &str| {
        let mut c = shipped();
        change(&mut c.world.inquiry);
        let found = validate(&c)
            .into_iter()
            .any(|i| i.severity == Severity::Error && i.message.contains(says));
        assert!(found, "no error says '{says}'");
    };
    let errors: Vec<_> = (validate(&shipped().with_inquiry(true)).into_iter())
        .filter(|i| i.severity == Severity::Error)
        .collect();
    assert!(errors.is_empty(), "{errors:#?}");
    broken(&|q| q.decision[0].told.truth.clear(), "told's truth");
    broken(
        &|q| q.decision[0].why.dont_recall.clear(),
        "why's dont_recall",
    );
    broken(&|q| q.findings.misled.text.clear(), "text is 0");
    broken(&|q| q.decision[0].knew.text = "x".repeat(300), "1 to 210");
    broken(
        &|q| q.decision[0].knew.text = "Mould?".into(),
        "secret away",
    );
    broken(
        &|q| q.decision[0].knew.text = "{minister}?".into(),
        "{minister}",
    );
    broken(
        &|q| q.decision[0].dilemma = "typo".into(),
        "no such dilemma",
    );
    broken(
        &|q| q.decision[0].dilemma = "port_strike".into(),
        "secret briefing",
    );
    broken(
        &|q| q.decision[1].dilemma = "three_ships".into(),
        "conflicting",
    );
    broken(&|q| q.decision[0].choices.push("typo".into()), "no option");
    broken(
        &|q| {
            q.decision[0]
                .choices
                .push("Tell the country everything".into())
        },
        "tells",
    );
    broken(
        &|q| q.decision[1].minister = Some("health".into()),
        "no account",
    );
    broken(&|q| q.decision[1].weight = 0, "weight");
    broken(&|q| q.counsel.minister = "typo".into(), "unknown minister");
    broken(&|q| q.counsel.nothing.clear(), "nothing is 0");
    broken(&|q| q.chance = 1.5, "0 to 1");
    broken(&|q| q.report_in = 0, "report_in");
    broken(&|q| q.truth.why.clear(), "no why");
    broken(
        &|q| q.truth.effects.extend([("treasury".to_string(), -1)]),
        "only move voters",
    );
    broken(
        &|q| {
            q.enabled = true;
            q.decision.clear();
        },
        "no [[decision]]",
    );
}
