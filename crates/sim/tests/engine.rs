use sim::validate::{Severity, validate};
use sim::{Content, Ending, Game};
use std::sync::Arc;

const WORLD: &str = r#"
[game]
title = "Test"
country = "Testland"
turns_per_term = 3
terms = 2

[cabinet]
heeded = 5
overruled = 30
sidelined = 0
resign_below = 20
max_resignations = 2
resignation_effects = { press = -10 }

[politics]
press_bias_left = 2.0
bias_every = 1
min_decisions = 1

[[stats]]
id = "treasury"
name = "Treasury"
start = 20
fail_below = 0
fail_text = "Broke."

[[stats]]
id = "press"
name = "Press"
start = 50

[[factions]]
id = "people"
name = "People"
start = 60
weight = 1.0

[[advisors]]
id = "hawk"
name = "Hawk"
role = "Minister of Money"

[[advisors]]
id = "dove"
name = "Dove"
role = "Minister of Kindness"
"#;

const DILEMMAS: &str = r#"
[[dilemma]]
id = "spend"
title = "Spend?"
text = "Spend money."
once = false
cooldown = 1

[[dilemma.options]]
label = "Splurge"
lean = -3
effects = { treasury = -30 }
why = { treasury = "Spent it all." }
[[dilemma.options.advice]]
advisor = "hawk"
stance = "against"
text = "No."

[[dilemma.options]]
label = "Save"
effects = { treasury = 1, people = -1 }
why = { treasury = "Saved.", people = "Mean." }
set_flags = ["saver"]
followup = "reward"
[[dilemma.options.advice]]
advisor = "hawk"
stance = "for"
text = "Yes."
[[dilemma.options.advice]]
advisor = "dove"
stance = "against"
text = "Mean."
[[dilemma.options.delayed]]
in_turns = 1
text = "Interest arrives."
effects = { treasury = 2 }
chance = 1.0

[[dilemma]]
id = "reward"
title = "Reward"
text = "You saved."
followup_only = true
[[dilemma.callbacks]]
requires = { flags = ["saver"] }
text = "Because you saved."

[[dilemma.options]]
label = "Bank it"
effects = { treasury = 5, people = -1 }
why = { treasury = "Banked.", people = "Stingy." }
[[dilemma.options.advice]]
advisor = "dove"
stance = "against"
text = "Share it."
[[dilemma.options.advice]]
advisor = "hawk"
stance = "for"
text = "Bank it."

[[dilemma.options]]
label = "Give it away"
effects = { people = 5, treasury = -1 }
why = { people = "Generous.", treasury = "Gone." }
[[dilemma.options.advice]]
advisor = "hawk"
stance = "against"
text = "Waste."
[[dilemma.options.callbacks]]
requires = { flags = ["saver"] }
text = "Your thrift earlier makes this generosity believable."
effects = { people = 2 }
"#;

fn content() -> Arc<Content> {
    Arc::new(Content::from_strs(WORLD, &[DILEMMAS]).unwrap())
}

#[test]
fn test_content_is_valid() {
    let issues = validate(&content());
    assert!(
        issues.iter().all(|i| i.severity != Severity::Error),
        "{issues:#?}"
    );
}

#[test]
fn collapse_ends_game_with_explained_consequence() {
    let mut g = Game::new(content(), 1);
    assert_eq!(g.current_dilemma().unwrap().id, "spend");
    let r = g.choose(0).unwrap();
    assert_eq!(r.consequences[0].why, "Spent it all.");
    assert!(matches!(r.ending, Some(Ending::Collapse { .. })));
    assert_eq!(g.value("treasury"), 0, "clamped at min");
}

#[test]
fn followups_briefing_callbacks_and_option_callbacks() {
    let mut g = Game::new(content(), 1);
    let r = g.choose(1).unwrap();
    // Delayed effect fired with its origin attached.
    let echo = r
        .events
        .iter()
        .find(|e| e.text == "Interest arrives.")
        .unwrap();
    assert_eq!(echo.origin.as_ref().unwrap().choice, "Save");
    // Followup comes next, and its briefing remembers the past.
    assert_eq!(g.current_dilemma().unwrap().id, "reward");
    assert_eq!(g.briefing().len(), 2);
    let r = g.choose(1).unwrap();
    assert_eq!(r.callbacks.len(), 1);
    assert_eq!(r.changes["people"], 7, "5 direct + 2 from the callback");
}

#[test]
fn overruled_ministers_resign_and_cabinet_can_collapse() {
    let mut g = Game::new(content(), 1);
    // Save: dove is against (-30 → 30). Then Bank it: dove against again → resigns.
    g.choose(1).unwrap();
    assert_eq!(g.confidence("dove"), 30);
    let press_before = g.value("press");
    let r = g.choose(0).unwrap();
    assert!(r.cabinet.iter().any(|c| c.advisor == "dove" && c.resigned));
    assert!(!g.in_cabinet("dove"));
    assert!(g.state.flags.contains("resigned_dove"));
    assert!(g.value("press") <= press_before - 10);
}

#[test]
fn press_is_harsher_on_left_governments() {
    // "Splurge" is lean -3, but it bankrupts us; use a world with money.
    let rich = WORLD.replace("start = 20\nfail_below", "start = 90\nfail_below");
    let c = Arc::new(Content::from_strs(&rich, &[DILEMMAS]).unwrap());
    let mut g = Game::new(c, 1);
    let before = g.value("press");
    g.choose(0).unwrap();
    assert!(g.lean() < -2.0);
    assert_eq!(g.lean_label(), "Left");
    assert!(g.value("press") < before, "left lean costs press");
}

#[test]
fn same_seed_same_game() {
    let play = |seed| {
        let mut g = Game::new(content(), seed);
        let mut trace = Vec::new();
        while !g.is_over() {
            if g.forming_government().is_some() {
                g.form_government(g.default_government()).unwrap();
                continue;
            }
            trace.push(g.current_dilemma().unwrap().id.clone());
            g.choose(1).unwrap();
        }
        (
            trace,
            g.state
                .elections
                .iter()
                .map(|e| e.share)
                .collect::<Vec<_>>(),
        )
    };
    assert_eq!(play(42), play(42));
}

#[test]
fn validator_enforces_design_rules() {
    let bad = r#"
[[dilemma]]
id = "bad"
title = "Bad"
text = "x"
requires = { flags = ["never_set"] }
[[dilemma.options]]
label = "a"
effects = { nonexistent = 1, treasury = 2 }
followup = "missing"
"#;
    let c = Content::from_strs(WORLD, &[bad]).unwrap();
    let msgs: Vec<String> = validate(&c).into_iter().map(|i| i.message).collect();
    let all = msgs.join("\n");
    for needle in [
        "unknown meter 'nonexistent'",
        "unknown dilemma 'missing'",
        "never_set",
        "at least 2 options",
        "has no `why`",
        "free lunch",
        "every option needs an opponent",
        "at least two ministers",
    ] {
        assert!(all.contains(needle), "missing '{needle}' in:\n{all}");
    }
}

#[test]
fn any_flags_needs_one_of_the_flags() {
    let mut g = Game::new(content(), 1);
    let r = sim::content::Requirements {
        any_flags: vec!["saver".into(), "spender".into()],
        ..Default::default()
    };
    assert!(!g.meets(&r), "neither flag set");
    g.state.flags.insert("saver".into());
    assert!(g.meets(&r), "one of the flags is enough");

    let bad = r#"
[[dilemma]]
id = "bad"
title = "Bad"
text = "x"
requires = { any_flags = ["never_a", "never_b"] }
[[dilemma.options]]
label = "a"
effects = { treasury = 2 }
"#;
    let c = Content::from_strs(WORLD, &[bad]).unwrap();
    let all: Vec<String> = validate(&c).into_iter().map(|i| i.message).collect();
    assert!(
        all.iter().any(|m| m.contains("any_flags lists no flag")),
        "{all:#?}"
    );
}

/// The shipped content must always validate. This is the CI gate that
/// protects main from broken automated content.
#[test]
fn shipped_content_validates() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let c = Content::load_dir(&dir).expect("content loads");
    let errors: Vec<_> = validate(&c)
        .into_iter()
        .filter(|i| i.severity == Severity::Error)
        .collect();
    assert!(errors.is_empty(), "{errors:#?}");
    assert!(c.dilemmas.len() >= 30);
}

#[test]
fn hidden_stat_bands_follow_fail_line_and_words() {
    use sim::content::{FACTION_BANDS, STAT_BANDS, band_index};
    // At or below the floor is always the worst band; max is the best.
    assert_eq!(band_index(0, 0, 100, 4), 0);
    assert_eq!(band_index(-5, 0, 100, 4), 0);
    assert_eq!(band_index(24, 0, 100, 4), 0);
    assert_eq!(band_index(25, 0, 100, 4), 1);
    assert_eq!(band_index(100, 0, 100, 4), 3);
    assert_eq!(band_index(10, 20, 100, 4), 0);
    let c = content();
    let treasury = c.meter("treasury").unwrap();
    assert_eq!(treasury.band(40, &STAT_BANDS), "strained");
    let people = c.meter("people").unwrap();
    assert_eq!(people.band(60, &FACTION_BANDS), "content");

    let custom = WORLD.replace(
        "id = \"press\"\n",
        "id = \"press\"\nbands = [\"savage\", \"fair\"]\n",
    );
    let c = Content::from_strs(&custom, &[DILEMMAS]).unwrap();
    assert_eq!(c.meter("press").unwrap().band(49, &STAT_BANDS), "savage");
    assert_eq!(c.meter("press").unwrap().band(50, &STAT_BANDS), "fair");

    let bad = WORLD.replace("id = \"press\"\n", "id = \"press\"\nbands = [\"only\"]\n");
    let c = Content::from_strs(&bad, &[DILEMMAS]).unwrap();
    let all: Vec<String> = validate(&c).into_iter().map(|i| i.message).collect();
    assert!(
        all.iter().any(|m| m.contains("bands needs 2 to 6")),
        "{all:?}"
    );
}

const POLLS: &str = r#"
[polls]
stale_after = 2

[[polls.tiers]]
id = "cheap"
name = "Cheap poll"
margin = 6.0
cooldown = 3

[[polls.tiers]]
id = "dear"
name = "Dear poll"
margin = 1.0
cost = { treasury = -3 }
"#;

#[test]
fn polls_are_seeded_bounded_and_tighter_when_dearer() {
    let c = Arc::new(Content::from_strs(&format!("{WORLD}{POLLS}"), &[DILEMMAS]).unwrap());
    assert!(
        validate(&c).iter().all(|i| i.severity != Severity::Error),
        "{:?}",
        validate(&c)
    );

    // Same seed, same turn, same tier: the same poll.
    let mut a = Game::new(Arc::clone(&c), 9);
    let mut b = Game::new(Arc::clone(&c), 9);
    assert_eq!(a.commission_poll("cheap"), b.commission_poll("cheap"));

    // Polling never changes the game's own random stream.
    let mut plain = Game::new(Arc::clone(&c), 9);
    a.choose(0).unwrap();
    plain.choose(0).unwrap();
    assert_eq!(a.state.current, plain.state.current);

    // One poll a turn, cooldowns, and costs.
    let mut g = Game::new(Arc::clone(&c), 4);
    let before = g.value("treasury");
    g.commission_poll("dear").unwrap();
    assert_eq!(g.value("treasury"), before - 3);
    assert_eq!(g.can_poll("cheap"), Err(sim::PollError::AlreadyPolled));
    g.state.turn += 1;
    g.commission_poll("cheap").unwrap();
    g.state.turn += 2;
    assert_eq!(g.can_poll("cheap"), Err(sim::PollError::Cooldown(1)));
    assert!((g.poll_freshness(g.latest_poll().unwrap()) - 0.0).abs() < 1e-6);

    // The truth is always inside the range; the dearer poll errs less.
    let (mut err_cheap, mut err_dear) = (0.0f32, 0.0f32);
    for seed in 0..200 {
        for (tier, err) in [("cheap", &mut err_cheap), ("dear", &mut err_dear)] {
            let mut g = Game::new(Arc::clone(&c), seed);
            let poll = g.commission_poll(tier).unwrap();
            let truth = g.value("people") as f32;
            let r = poll.factions["people"];
            assert!(r.low <= truth && truth <= r.high, "{tier} {r:?} vs {truth}");
            assert!(poll.vote.low <= g.projected_vote() && g.projected_vote() <= poll.vote.high);
            *err += (r.estimate - truth).abs();
        }
    }
    assert!(err_dear < err_cheap / 3.0, "{err_dear} vs {err_cheap}");

    // A poll you can't afford is refused rather than bankrupting you.
    let poor = WORLD.replace("start = 20\nfail_below = 0", "start = 3\nfail_below = 0");
    let c = Arc::new(Content::from_strs(&format!("{poor}{POLLS}"), &[DILEMMAS]).unwrap());
    let g = Game::new(c, 1);
    assert_eq!(g.can_poll("dear"), Err(sim::PollError::CannotAfford));

    // Validator: a tighter tier must cost more.
    let swapped = POLLS.replace("treasury = -3", "treasury = 0");
    let c = Content::from_strs(&format!("{WORLD}{swapped}"), &[DILEMMAS]).unwrap();
    let all: Vec<String> = validate(&c).into_iter().map(|i| i.message).collect();
    assert!(all.iter().any(|m| m.contains("cost more")), "{all:?}");
}

#[test]
fn ministers_turn_disloyal_or_loyal_after_quarters_of_low_or_high_confidence() {
    let world = WORLD
        .replace(
            "overruled = 30",
            "overruled = 2\ndisloyal_below = 35\ndisloyal_after = 2\nloyal_above = 75\nloyal_after = 2",
        )
        .replace("heeded = 5", "heeded = 2")
        .replace("start = 20\nfail_below", "start = 90\nfail_below")
        .replace(
            "role = \"Minister of Money\"",
            "role = \"Minister of Money\"\nconfidence = 80\nloyal_text = \"Hawk will take a bullet for you.\"",
        )
        .replace(
            "role = \"Minister of Kindness\"",
            "role = \"Minister of Kindness\"\nconfidence = 30\ndisloyal_text = \"Dove is briefing against you.\"",
        );
    let c = Arc::new(Content::from_strs(&world, &[DILEMMAS]).unwrap());
    assert!(
        validate(&c).iter().all(|i| i.severity != Severity::Error),
        "{:#?}",
        validate(&c)
    );
    let play = || {
        let mut g = Game::new(Arc::clone(&c), 7);
        // Save (hawk for, dove against), then Bank it (the same again).
        let first = g.choose(1).unwrap();
        assert!(
            !g.state.flags.contains("disloyal_dove"),
            "one quarter is not enough"
        );
        assert!(first.events.iter().all(|e| !e.text.contains("briefing")));
        let second = g.choose(0).unwrap();
        (g, second)
    };
    let (g, r) = play();
    assert!(g.state.flags.contains("disloyal_dove"));
    assert!(g.state.flags.contains("loyal_hawk"));
    assert!(!g.state.flags.contains("loyal_dove"));
    assert!(
        r.events
            .iter()
            .any(|e| e.text == "Dove is briefing against you.")
    );
    assert!(
        r.events
            .iter()
            .any(|e| e.text == "Hawk will take a bullet for you.")
    );
    // Deterministic: the same seed gives the same flags and log.
    let (g2, _) = play();
    assert_eq!(g.state.flags, g2.state.flags);
    assert_eq!(
        g.state.log.iter().map(|e| &e.text).collect::<Vec<_>>(),
        g2.state.log.iter().map(|e| &e.text).collect::<Vec<_>>()
    );
}

#[test]
fn validator_rejects_disloyalty_below_resignation() {
    let world = WORLD.replace(
        "overruled = 30",
        "overruled = 30\ndisloyal_below = 20\ndisloyal_after = 2",
    );
    let c = Arc::new(Content::from_strs(&world, &[DILEMMAS]).unwrap());
    assert!(
        validate(&c)
            .iter()
            .any(|i| i.severity == Severity::Error && i.message.contains("disloyal_below"))
    );
}

#[test]
fn plotter_stays_quiet_on_the_option_that_hurts_you_most() {
    // Splurge (treasury -30) is the worst option, Save the best. Hawk argues
    // against Splurge and for Save; as a plotter he says neither.
    let world = WORLD.replace(
        "role = \"Minister of Money\"",
        "role = \"Minister of Money\"\nagenda = \"plotter\"",
    );
    let c = Arc::new(Content::from_strs(&world, &[DILEMMAS]).unwrap());
    let g = Game::new(Arc::clone(&c), 1);
    assert_eq!(g.agenda("hawk"), sim::content::Agenda::Plotter);
    let d = g.current_dilemma().unwrap();
    let said = |i: usize| -> Vec<String> {
        g.advice(&d.options[i])
            .map(|a| format!("{}:{:?}", a.advisor, a.stance))
            .collect()
    };
    assert!(said(0).is_empty(), "{:?}", said(0));
    assert_eq!(said(1), vec!["dove:Against".to_string()]);
    // Hawk still minds privately: picking Splurge costs his confidence.
    assert!(g.cabinet_deltas(d, 0)["hawk"] < 0);

    // A loyalist (the default) says everything.
    let honest = Game::new(content(), 1);
    let d = honest.current_dilemma().unwrap();
    assert_eq!(honest.advice(&d.options[0]).count(), 1);
    assert_eq!(honest.advice(&d.options[1]).count(), 2);
}

#[test]
fn agendas_are_drawn_deterministically_and_capped() {
    let world = WORLD.replace(
        "resignation_effects = { press = -10 }",
        "resignation_effects = { press = -10 }\nagendas = { plotter = 1 }\nmax_plotters = 1",
    );
    let c = Arc::new(Content::from_strs(&world, &[DILEMMAS]).unwrap());
    for seed in 0..20 {
        let a = Game::new(Arc::clone(&c), seed).state.agendas;
        assert_eq!(a, Game::new(Arc::clone(&c), seed).state.agendas);
        let plotters = a
            .values()
            .filter(|x| **x == sim::content::Agenda::Plotter)
            .count();
        assert_eq!(plotters, 1, "max_plotters caps the draw");
    }
    // Drawing agendas uses its own stream: the first dilemma is unchanged.
    assert_eq!(
        Game::new(Arc::clone(&c), 5).state.current,
        Game::new(content(), 5).state.current
    );
}

#[test]
fn a_successor_takes_the_seat_with_a_fresh_relationship() {
    let world = WORLD.replace("max_resignations = 2", "max_resignations = 3").replace(
        "role = \"Minister of Kindness\"\n",
        "role = \"Minister of Kindness\"\n\n[[advisors.successors]]\nname = \"Wren\"\nbio = \"A backbench whip who owes you the job.\"\n",
    );
    let c = Arc::new(Content::from_strs(&world, &[DILEMMAS]).unwrap());
    assert!(
        validate(&c)
            .iter()
            .all(|i| !i.message.contains("successor")),
        "successors validate"
    );
    let mut g = Game::new(c, 1);
    g.choose(1).unwrap();
    g.state.flags.insert("disloyal_dove".into());
    let r = g.choose(0).unwrap();
    assert!(r.cabinet.iter().any(|c| c.advisor == "dove" && c.resigned));
    assert_eq!(r.appointments.len(), 1);
    assert_eq!(r.appointments[0].name, "Wren");
    assert_eq!(r.appointments[0].replaces, "Dove");
    // The seat is filled, with no inherited grudge...
    assert!(g.in_cabinet("dove"));
    assert_eq!(g.minister_name("dove"), "Wren");
    assert_eq!(g.portrait_id("dove"), "dove_2");
    assert_eq!(g.confidence("dove"), 60);
    assert!(!g.state.flags.contains("disloyal_dove"));
    // ...but the resignation still happened and still counts.
    assert!(g.state.flags.contains("resigned_dove"));
    assert_eq!(g.state.resigned, vec!["dove".to_string()]);
    assert_eq!(g.resigned_names(), vec!["Dove".to_string()]);
}

#[test]
fn without_successors_a_seat_stays_empty() {
    let mut g = Game::new(content(), 1);
    g.choose(1).unwrap();
    let r = g.choose(0).unwrap();
    assert!(r.appointments.is_empty());
    assert!(!g.in_cabinet("dove"));
    assert_eq!(g.minister_name("dove"), "Dove");
}

#[test]
fn validator_rejects_a_successor_without_a_bio() {
    let world = WORLD.replace(
        "role = \"Minister of Kindness\"\n",
        "role = \"Minister of Kindness\"\n\n[[advisors.successors]]\nname = \"Wren\"\nbio = \"\"\n",
    );
    let c = Content::from_strs(&world, &[DILEMMAS]).unwrap();
    assert!(
        validate(&c)
            .iter()
            .any(|i| i.message.contains("name and a one-line bio"))
    );
}

/// The test world with reshuffles switched on and successors lined up.
fn reshuffle_content(extra: &str) -> Arc<Content> {
    let world = WORLD
        .replace(
            "resignation_effects = { press = -10 }\n",
            &format!("resignation_effects = {{ press = -10 }}\nreshuffles_per_term = 1\n{extra}"),
        )
        .replace(
            "role = \"Minister of Money\"\n",
            "role = \"Minister of Money\"\n\n[[advisors.successors]]\nname = \"Kite\"\nbio = \"An auditor.\"\n",
        )
        .replace(
            "role = \"Minister of Kindness\"\n",
            "role = \"Minister of Kindness\"\n\n[[advisors.successors]]\nname = \"Wren\"\nbio = \"A whip.\"\n\n[[advisors.successors]]\nname = \"Finch\"\nbio = \"A nurse.\"\n",
        );
    Arc::new(Content::from_strs(&world, &[DILEMMAS]).unwrap())
}

/// Take the last option of whatever is on the desk (never the ruinous one).
fn play_safe(g: &mut Game) {
    let n = g.current_dilemma().unwrap().options.len();
    g.choose(n - 1).unwrap();
}

#[test]
fn a_reshuffle_swaps_a_minister_without_counting_as_a_resignation() {
    let c = reshuffle_content("reshuffle_effects = { press = -5 }\n");
    assert!(
        validate(&c)
            .iter()
            .all(|i| i.severity != Severity::Error && !i.message.contains("reshuffle")),
        "reshuffle config validates"
    );
    let mut g = Game::new(c, 1);
    g.state.flags.insert("disloyal_dove".into());
    g.state.confidence.insert("dove".into(), 25);
    let a = g.reshuffle("dove").unwrap();
    assert_eq!(a.name, "Wren");
    assert_eq!(a.replaces, "Dove");
    // The cost is paid, the grudge is gone, the seat is filled...
    assert_eq!(g.value("press"), 45);
    assert_eq!(g.minister_name("dove"), "Wren");
    assert_eq!(g.confidence("dove"), 60);
    assert!(g.in_cabinet("dove"));
    assert!(!g.state.flags.contains("disloyal_dove"));
    assert!(g.state.flags.contains("sacked_dove"));
    // ...and nobody resigned.
    assert!(g.state.resigned.is_empty());
    assert!(!g.state.flags.contains("resigned_dove"));
    // Once a term.
    assert_eq!(
        g.can_reshuffle("hawk"),
        Err(sim::ReshuffleError::UsedThisTerm)
    );
    assert!(matches!(
        g.state.actions.last(),
        Some(sim::Action::Reshuffle { advisor, candidate: None }) if advisor == "dove"
    ));
    // A new term brings a new reshuffle; replays reproduce it.
    while g.term() < 2 {
        play_safe(&mut g);
    }
    assert_eq!(g.reshuffles_left(), 1);
    g.reshuffle("hawk").unwrap();
    assert_eq!(g.minister_name("hawk"), "Kite");
    assert_eq!(
        g.can_reshuffle("hawk"),
        Err(sim::ReshuffleError::UsedThisTerm)
    );
    let replayed = g.to_replay().unwrap().run(Arc::clone(&g.content)).unwrap();
    assert_eq!(
        serde_json::to_string(&replayed.state).unwrap(),
        serde_json::to_string(&g.state).unwrap()
    );
}

#[test]
fn a_sacked_ministers_successor_who_resigns_is_named_right() {
    let mut g = Game::new(reshuffle_content(""), 1);
    g.reshuffle("dove").unwrap();
    // Wren is overruled on "Save" and walks out; Finch takes over.
    g.state.confidence.insert("dove".into(), 25);
    let r = g.choose(1).unwrap();
    assert!(r.cabinet.iter().any(|c| c.advisor == "dove" && c.resigned));
    assert_eq!(r.appointments[0].name, "Finch");
    assert_eq!(r.appointments[0].replaces, "Wren");
    assert_eq!(g.resigned_names(), vec!["Wren".to_string()]);
    assert!(g.in_cabinet("dove"));
}

#[test]
fn a_reshuffle_can_pass_over_the_first_in_line() {
    let mut g = Game::new(reshuffle_content(""), 1);
    let names = |g: &Game| -> Vec<String> {
        g.candidates("dove")
            .iter()
            .map(|(_, s)| s.name.clone())
            .collect()
    };
    assert_eq!(names(&g), ["Wren", "Finch"]);
    // Somebody not in line for the seat is refused, and nothing is spent.
    assert!(matches!(
        g.reshuffle_to("dove", Some(7)),
        Err(sim::ReshuffleError::NotACandidate)
    ));
    assert_eq!(g.reshuffles_left(), 1);
    // Choose Finch, the second in line: Wren stays in line.
    let a = g.reshuffle_to("dove", Some(1)).unwrap();
    assert_eq!(a.name, "Finch");
    assert_eq!(g.minister_name("dove"), "Finch");
    assert_eq!(g.portrait_id("dove"), "dove_3");
    assert_eq!(names(&g), ["Wren"]);
    assert!(matches!(
        g.state.actions.last(),
        Some(sim::Action::Reshuffle {
            candidate: Some(1),
            ..
        })
    ));
    // A replay makes the same choice.
    let replayed = g.to_replay().unwrap().run(Arc::clone(&g.content)).unwrap();
    assert_eq!(
        serde_json::to_string(&replayed.state).unwrap(),
        serde_json::to_string(&g.state).unwrap()
    );
    // Finch walks out over "Save"; the one you passed over steps in.
    g.state.confidence.insert("dove".into(), 25);
    let r = g.choose(1).unwrap();
    assert_eq!(r.appointments[0].name, "Wren");
    assert_eq!(r.appointments[0].replaces, "Finch");
    assert_eq!(g.resigned_names(), vec!["Finch".to_string()]);
    assert_eq!(g.portrait_id("dove"), "dove_2");
    assert!(g.candidates("dove").is_empty());
}

#[test]
fn a_save_without_picks_keeps_its_successors_in_listed_order() {
    let mut g = Game::new(reshuffle_content(""), 1);
    g.reshuffle("dove").unwrap();
    // Older saves have no record of picks: the order in content holds.
    g.state.picks.clear();
    assert_eq!(g.minister_name("dove"), "Wren");
    assert_eq!(g.portrait_id("dove"), "dove_2");
    let left: Vec<_> = g.candidates("dove").iter().map(|(i, _)| *i).collect();
    assert_eq!(left, [1]);
}

#[test]
fn reshuffles_are_off_unless_configured_and_never_pay() {
    let mut g = Game::new(content(), 1);
    assert_eq!(g.can_reshuffle("dove"), Err(sim::ReshuffleError::Off));
    assert!(g.reshuffle("dove").is_err());
    let c = reshuffle_content("reshuffle_effects = { press = 5 }\n");
    assert!(
        validate(&c)
            .iter()
            .any(|i| i.severity == Severity::Error && i.message.contains("reshuffle effect"))
    );
}

#[test]
fn a_successors_leaning_changes_what_they_argue() {
    let world = WORLD
        .replace(
            "resignation_effects = { press = -10 }\n",
            "resignation_effects = { press = -10 }\nreshuffles_per_term = 1\n",
        )
        .replace(
            "role = \"Minister of Money\"\n",
            "role = \"Minister of Money\"\n\n[[advisors.successors]]\nname = \"Kite\"\nbio = \"An auditor.\"\nleaning = -2\nbias = \"a soft touch on spending\"\n",
        );
    let c = Arc::new(Content::from_strs(&world, &[DILEMMAS]).unwrap());
    assert!(validate(&c).iter().all(|i| !i.message.contains("leaning")));
    let mut g = Game::new(c, 1);
    assert_eq!(g.current_dilemma().unwrap().id, "spend");
    let warns = |g: &Game| {
        let d = g.current_dilemma().unwrap();
        g.advice(&d.options[0]).any(|a| a.advisor == "hawk")
    };
    // The original Minister of Money warns against splurging...
    assert!(warns(&g));
    assert_eq!(g.seat_leaning("hawk"), 0);
    // ...his left-leaning successor keeps that warning to himself, but
    // still backs saving, which leans neither way.
    let a = g.reshuffle("hawk").unwrap();
    assert_eq!(a.bio, "An auditor. Seen as a soft touch on spending.");
    assert_eq!(g.seat_leaning("hawk"), -2);
    assert!(!warns(&g));
    let d = g.current_dilemma().unwrap();
    assert!(g.advice(&d.options[1]).any(|a| a.advisor == "hawk"));
}

#[test]
fn validator_rejects_a_leaning_without_a_bias_or_out_of_range() {
    for (leaning, bias, msg) in [(2, "", "needs a bias"), (5, "a zealot", "must be -3..3")] {
        let world = WORLD.replace(
            "role = \"Minister of Kindness\"\n",
            &format!(
                "role = \"Minister of Kindness\"\n\n[[advisors.successors]]\nname = \"Wren\"\nbio = \"A whip.\"\nleaning = {leaning}\nbias = \"{bias}\"\n"
            ),
        );
        let c = Content::from_strs(&world, &[DILEMMAS]).unwrap();
        assert!(
            validate(&c).iter().any(|i| i.message.contains(msg)),
            "{msg}"
        );
    }
}

#[test]
fn after_a_resignation_you_may_appoint_someone_else_in_line() {
    let mut g = Game::new(reshuffle_content(""), 1);
    // Dove is overruled twice and walks out; Wren, first in line, comes in.
    g.choose(1).unwrap();
    let r = g.choose(0).unwrap();
    assert!(r.cabinet.iter().any(|c| c.advisor == "dove" && c.resigned));
    assert_eq!(r.appointments[0].name, "Wren");
    assert!(g.can_appoint("dove"));
    assert!(!g.can_appoint("hawk"));
    assert_eq!(g.candidate_portrait_id("dove", 1), "dove_3");
    // Only a seat a resignation just filled, and only someone in line.
    assert_eq!(
        g.appoint_instead("hawk", 0).unwrap_err(),
        sim::AppointError::NotOpen
    );
    assert_eq!(
        g.appoint_instead("dove", 7).unwrap_err(),
        sim::AppointError::NotACandidate
    );
    let press = g.value("press");
    let a = g.appoint_instead("dove", 1).unwrap();
    assert_eq!(a.name, "Finch");
    assert_eq!(a.replaces, "Dove");
    // Finch holds the seat, free of charge; Wren goes back in line.
    assert_eq!(g.value("press"), press);
    assert_eq!(g.minister_name("dove"), "Finch");
    assert_eq!(g.portrait_id("dove"), "dove_3");
    assert_eq!(g.state.appointed["dove"], 1);
    let left: Vec<_> = g.candidates("dove").iter().map(|(i, _)| *i).collect();
    assert_eq!(left, [0]);
    assert_eq!(g.resigned_names(), vec!["Dove".to_string()]);
    // Settled: no second change of mind.
    assert!(!g.can_appoint("dove"));
    assert!(matches!(
        g.state.actions.last(),
        Some(sim::Action::Appoint { candidate: 1, .. })
    ));
    let replayed = g.to_replay().unwrap().run(Arc::clone(&g.content)).unwrap();
    assert_eq!(
        serde_json::to_string(&replayed.state).unwrap(),
        serde_json::to_string(&g.state).unwrap()
    );
}

#[test]
fn the_chance_to_appoint_someone_else_ends_with_the_next_decision() {
    let mut g = Game::new(reshuffle_content(""), 1);
    g.choose(1).unwrap();
    g.choose(0).unwrap();
    assert!(g.can_appoint("dove"));
    play_safe(&mut g);
    assert!(!g.can_appoint("dove"));
    assert_eq!(
        g.appoint_instead("dove", 1).unwrap_err(),
        sim::AppointError::NotOpen
    );
    assert_eq!(g.minister_name("dove"), "Wren");
}

// ---------------------------------------------------------------- swaps ---

/// Reshuffle content where Hawk is a straight, rosy dealer and Dove a
/// shady, gloomy one, so who sits where changes what you're told.
fn swap_content(grudge: i32) -> Arc<Content> {
    let world = WORLD
        .replace(
            "resignation_effects = { press = -10 }\n",
            &format!(
                "resignation_effects = {{ press = -10 }}\nreshuffles_per_term = 1\nmove_grudge = {grudge}\n"
            ),
        )
        .replace(
            "role = \"Minister of Money\"\n",
            "role = \"Minister of Money\"\nhonesty = 90\nslant = \"rosy\"\n\n[[advisors.successors]]\nname = \"Kite\"\nbio = \"An auditor.\"\n",
        )
        .replace(
            "role = \"Minister of Kindness\"\n",
            "role = \"Minister of Kindness\"\nhonesty = 30\nslant = \"gloomy\"\n\n[[advisors.successors]]\nname = \"Wren\"\nbio = \"A whip.\"\n",
        );
    Arc::new(Content::from_strs(&world, &[DILEMMAS]).unwrap())
}

#[test]
fn reshuffle_night_swaps_who_sits_where() {
    let c = swap_content(-6);
    assert!(
        validate(&c).iter().all(|i| i.severity != Severity::Error),
        "move_grudge validates"
    );
    let mut g = Game::new(c, 1);
    g.state.confidence.insert("hawk".into(), 70);
    g.state.confidence.insert("dove".into(), 50);
    g.state
        .agendas
        .insert("dove".into(), sim::content::Agenda::Plotter);
    g.state.flags.insert("disloyal_dove".into());
    let press = g.value("press");
    let entry = g.swap("hawk", "dove").unwrap();
    assert!(
        entry
            .text
            .contains("Hawk moves from Minister of Money to Minister of Kindness")
    );
    assert!(entry.text.contains("Dove takes Minister of Money"));
    // Who they are moved with them...
    assert_eq!(g.minister_name("hawk"), "Dove");
    assert_eq!(g.minister_name("dove"), "Hawk");
    assert_eq!(g.portrait_id("hawk"), "dove");
    assert_eq!(g.seat_honesty("hawk"), 30);
    assert_eq!(g.seat_honesty("dove"), 90);
    assert_eq!(g.seat_slant("dove"), sim::content::Slant::Rosy);
    assert_eq!(g.agenda("hawk"), sim::content::Agenda::Plotter);
    assert!(g.state.flags.contains("disloyal_hawk"));
    assert!(!g.state.flags.contains("disloyal_dove"));
    // ...less the grudge of being moved.
    assert_eq!(g.confidence("dove"), 64);
    assert_eq!(g.confidence("hawk"), 44);
    // No press cost, and it was the term's reshuffle.
    assert_eq!(g.value("press"), press);
    assert_eq!(g.reshuffles_left(), 0);
    assert_eq!(
        g.can_reshuffle("dove"),
        Err(sim::ReshuffleError::UsedThisTerm)
    );
    assert_eq!(g.state.resigned.len(), 0);
}

#[test]
fn a_loyal_ally_takes_a_move_in_their_stride() {
    let mut g = Game::new(swap_content(-6), 1);
    g.state.flags.insert("loyal_hawk".into());
    let (h, d) = (g.confidence("hawk"), g.confidence("dove"));
    g.swap("hawk", "dove").unwrap();
    assert_eq!(g.confidence("dove"), h, "the ally loses nothing");
    assert_eq!(g.confidence("hawk"), d - 6);
    assert!(g.state.flags.contains("loyal_dove"));
    assert!(!g.state.flags.contains("loyal_hawk"));
}

#[test]
fn a_swap_never_forces_a_resignation() {
    let mut g = Game::new(swap_content(-6), 1);
    assert_eq!(
        g.can_swap("hawk", "hawk"),
        Err(sim::ReshuffleError::SameSeat)
    );
    g.state.confidence.insert("dove".into(), 26);
    assert_eq!(
        g.can_swap("hawk", "dove"),
        Err(sim::ReshuffleError::WouldResign)
    );
    assert!(g.swap("hawk", "dove").is_err());
    assert_eq!(g.minister_name("hawk"), "Hawk");
    assert!(g.state.actions.is_empty());
    // Off without reshuffles.
    let g = Game::new(Arc::new(Content::from_strs(WORLD, &[DILEMMAS]).unwrap()), 1);
    assert_eq!(g.can_swap("hawk", "dove"), Err(sim::ReshuffleError::Off));
}

#[test]
fn a_moved_minister_who_resigns_is_replaced_from_the_seats_own_line() {
    let mut g = Game::new(swap_content(0), 1);
    g.swap("hawk", "dove").unwrap();
    // Hawk now sits in Dove's seat; Dove's seat is overruled on "Save".
    g.state.confidence.insert("dove".into(), 25);
    let r = g.choose(1).unwrap();
    assert!(r.cabinet.iter().any(|c| c.advisor == "dove" && c.resigned));
    assert_eq!(r.appointments[0].name, "Wren");
    assert_eq!(r.appointments[0].replaces, "Hawk");
    assert_eq!(g.resigned_names(), vec!["Hawk".to_string()]);
    assert_eq!(g.minister_name("dove"), "Wren");
    assert_eq!(g.portrait_id("dove"), "dove_2");
    // Dove is still at the Treasury.
    assert_eq!(g.minister_name("hawk"), "Dove");
    // A swap replays like any other action.
    let mut g = Game::new(swap_content(-6), 1);
    g.swap("hawk", "dove").unwrap();
    play_safe(&mut g);
    play_safe(&mut g);
    let replay = g.to_replay().unwrap();
    let c = Arc::clone(&g.content);
    let again = sim::Replay::from_json(&replay.to_json())
        .unwrap()
        .run(c)
        .unwrap();
    assert_eq!(
        serde_json::to_string(&again.state).unwrap(),
        serde_json::to_string(&g.state).unwrap()
    );
}
