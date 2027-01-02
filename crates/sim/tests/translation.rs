//! Dilemmas in another language (#79): the words change and the game
//! doesn't, whatever language it is saved, replayed or remembered in.

use sim::replay::Action;
use sim::validate::validate;
use sim::{Content, Game, Leader, Pronouns, SaveGame};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock};

const WORLD: &str = r#"
[game]
title = "T"
country = "C"
turns_per_term = 8
terms = 1
[election]
party = "Civic Union"
[[stats]]
id = "treasury"
name = "Treasury"
start = 50
[[factions]]
id = "unions"
name = "Unions"
start = 50
weight = 1.0
[[advisors]]
id = "finance"
name = "Ada Brandt"
role = "Finance"
"#;

const ENGLISH: &str = r#"
[[dilemma]]
id = "strike"
title = "The Strike"
advisor = "finance"
text = "The docks are out. {minister:finance} is counting."
image = "events/strike.png"
requires = { min_turn = 0 }
followup_only = false
[[dilemma.options]]
label = "Pay them, says the Civic Union"
outcome = "You pay."
effects = { treasury = -5, unions = 5 }
why = { treasury = "Wages cost money.", unions = "They asked for it." }
advice = [{ advisor = "finance", stance = "against", text = "We can't afford it." }]
set_flags = ["paid"]
delayed = [{ in_turns = 1, chance = 0.6, text = "The others want it too.", effects = { treasury = -2 } }]
[[dilemma.options]]
label = "Wait"
outcome = "You wait."
effects = { unions = -5 }
why = { unions = "They are cold." }
"#;

/// The English file with other words: everything else repeated.
fn french() -> String {
    [
        ("The Strike", "La grève"),
        (
            "The docks are out. {minister:finance} is counting.",
            "Les docks sont fermés.",
        ),
        ("Pay them, says", "Payer, dit"),
        ("You pay.", "Vous payez."),
        ("Wages cost money.", "Cela coûte cher."),
        ("We can't afford it.", "Trop cher."),
        ("The others want it too.", "Les autres aussi."),
        ("\"Wait\"", "\"Attendre\""),
    ]
    .iter()
    .fold(ENGLISH.to_string(), |s, (en, fr)| {
        assert!(s.contains(en), "{en}");
        s.replace(en, fr)
    })
}

static BASE: LazyLock<Content> = LazyLock::new(|| Content::from_strs(WORLD, &[ENGLISH]).unwrap());

fn lay(text: &str) -> (Content, Vec<String>) {
    let (c, issues) = BASE.translated(&[(PathBuf::from("fr.toml"), text.to_string())]);
    (c, issues.into_iter().map(|i| i.message).collect())
}

#[test]
fn a_translated_copy_changes_the_words_and_nothing_else() {
    let (c, issues) = lay(&french());
    assert!(issues.is_empty(), "{issues:#?}");
    let (d, was) = (&c.dilemmas[0], &BASE.dilemmas[0]);
    assert_eq!(d.title, "La grève");
    assert_eq!(d.options[0].why["treasury"], "Cela coûte cher.");
    // Left in English, as the copy has it.
    assert_eq!(d.options[0].why["unions"], "They asked for it.");
    assert_eq!(d.options[0].advice[0].text, "Trop cher.");
    assert_eq!(d.options[0].delayed[0].text, "Les autres aussi.");
    assert_eq!(
        d.options[0].delayed[0].chance,
        was.options[0].delayed[0].chance
    );
    assert_eq!(d.options[0].effects, was.options[0].effects);
    assert_eq!(d.image, was.image);
    assert_eq!(d.options[1].label, "Attendre");
    assert_eq!(d.options[1].key(), "Wait");
    assert_eq!(c.version(), BASE.version());
}

#[test]
fn a_short_translation_leaves_the_rest_in_english() {
    let (c, issues) = lay("[[dilemma]]\nid = \"strike\"\ntitle = \"La grève\"\n");
    assert!(issues.is_empty(), "{issues:#?}");
    assert_eq!(c.dilemmas[0].title, "La grève");
    assert_eq!(c.dilemmas[0].text, BASE.dilemmas[0].text);
    assert_eq!(c.dilemmas[0].options[1].label, "Wait");
}

#[test]
fn what_cannot_be_used_is_reported_and_stays_in_english() {
    for (text, says) in [
        ("id = \"stroke\"", "no dilemma 'stroke'"),
        ("title = \"T\"", "has no id"),
        ("id = \"strike\"\ntitle = \" \"", "title: empty"),
        ("id = \"strike\"\nadvisor = \"health\"", "advisor: must be"),
        (
            "id = \"strike\"\nsubtitle = \"T\"",
            "subtitle: the English has no",
        ),
        (
            "id = \"strike\"\ntext = \"{minister:health}\"",
            "{minister:health} isn't in the English",
        ),
        (
            "id = \"strike\"\n[[dilemma.options]]\nlabel = \"Payer\"",
            "options: has 1 entries and the English has 2",
        ),
        (
            "id = \"strike\"\n[[dilemma.options]]\neffects = { treasury = 9 }\n[[dilemma.options]]",
            "options.1.effects.treasury: must be -5",
        ),
        (
            "id = \"strike\"\n[[dilemma]]\nid = \"strike\"",
            "translated twice",
        ),
        ("id = ", "TOML"),
    ] {
        let (c, issues) = lay(&format!("[[dilemma]]\n{text}\n"));
        assert_eq!(issues.len(), 1, "{text}: {issues:#?}");
        assert!(issues[0].contains(says), "{text}: {issues:#?}");
        let json = |c: &Content| serde_json::to_string(&c.dilemmas).unwrap();
        assert_eq!(json(&c), json(&BASE), "{text}");
    }
}

/// A career started in one language goes on in the other: the game still
/// knows which option was taken, and so what came of it.
#[test]
fn a_save_works_in_every_language() {
    let leader = Leader {
        name: "Ines Hale".into(),
        pronouns: Pronouns::She,
        party: "Harbour League".into(),
        age: 50,
        portrait: "one".into(),
    };
    let in_english = Arc::new(BASE.with_leader(&leader));
    let in_french = Arc::new(lay(&french()).0.with_leader(&leader));
    for (from, to) in [(&in_english, &in_french), (&in_french, &in_english)] {
        let mut g = Game::new(Arc::clone(from), 1);
        g.choose(0).unwrap();
        let json = serde_json::to_string(&g.to_save()).unwrap();
        let save: SaveGame = serde_json::from_str(&json).unwrap();
        let g = Game::from_save(Arc::clone(to), save).expect("same rules");
        let o = &g.state.history[0];
        let taken = g.content.dilemmas[0].taken(o).expect("known");
        assert_eq!(taken.label, to.dilemmas[0].options[0].label);
        assert!(taken.label.contains("Harbour League"));
    }
}

/// The real content, with every option's label and every title translated:
/// each decision, number and random draw stays the same.
#[test]
fn a_whole_game_is_the_same_in_another_language() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content");
    let base = Content::load_dir(dir).expect("content loads");
    let mut text = String::new();
    for d in &base.dilemmas {
        text += &format!(
            "[[dilemma]]\nid = {:?}\ntitle = {:?}\n",
            d.id,
            format!("É {}", d.title)
        );
        for o in &d.options {
            text += &format!(
                "[[dilemma.options]]\nlabel = {:?}\n",
                format!("É {}", o.label)
            );
        }
    }
    for c in &base.world.crisis {
        text += &format!(
            "[[crisis]]\nid = {:?}\ntitle = {:?}\n",
            c.id,
            format!("É {}", c.title)
        );
    }
    let (other, issues) = base.translated(&[("all.toml".into(), text)]);
    assert!(issues.is_empty(), "{issues:#?}");
    assert_eq!(base.version(), other.version());
    let sc = &base.scenarios[0].id;
    assert_eq!(
        base.with_scenario(sc).unwrap().version(),
        other.with_scenario(sc).unwrap().version()
    );
    let (base, other) = (Arc::new(base), Arc::new(other));
    for seed in 0..5 {
        let (mut a, mut b) = (
            Game::new(base.clone(), seed),
            Game::new(other.clone(), seed),
        );
        while !a.is_over() {
            if a.forming_government().is_some() {
                let how = a.default_government();
                a.form_government(how.clone()).unwrap();
                b.form_government(how).unwrap();
                continue;
            }
            let n = a.available_options().len();
            let pick = a.available_options()[(a.state.turn as usize + seed as usize) % n].0;
            a.choose(pick).unwrap();
            b.choose(pick).unwrap();
            assert_eq!(a.state.values, b.state.values);
            assert_eq!(a.state.flags, b.state.flags);
            assert_eq!(a.state.current, b.state.current);
        }
        assert!(b.is_over());
        assert!(b.state.history[0].choice.starts_with('É'));
        assert!(matches!(a.state.actions[0], Action::Choose { .. }));
        assert_eq!(a.state.actions, b.state.actions);
    }
}

/// `polsim validate` checks the translations in the folder it checks.
#[test]
fn the_validator_reads_every_translation() {
    let dir = std::env::temp_dir().join(format!("sim-lang-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let write = |file: &str, text: &str| {
        let path = dir.join(file);
        std::fs::create_dir_all(path.parent().unwrap_or(Path::new("."))).unwrap();
        std::fs::write(path, text).unwrap();
    };
    write("world.toml", WORLD);
    write("dilemmas/strike.toml", ENGLISH);
    let new = |without: &[String]| -> Vec<String> {
        let c = Content::load_dir(&dir).unwrap();
        (validate(&c).into_iter())
            .map(|i| format!("{}: {}", i.location, i.message))
            .filter(|i| !without.contains(i))
            .collect()
    };
    let before = new(&[]);
    write("lang/fr.toml", "");
    write("lang/fr/dilemmas/strike.toml", &french());
    assert_eq!(new(&before), [""; 0]);
    let c = Content::load_dir(&dir).unwrap();
    assert_eq!(c.in_language("fr").0.dilemmas[0].title, "La grève");
    assert_eq!(c.in_language("de").0.dilemmas[0].title, "The Strike");

    // A label too long for its slip, a dilemma that isn't there, and a
    // language without its interface.
    let long = french().replace("Attendre", &"Attendre ".repeat(9));
    write("lang/fr/dilemmas/strike.toml", &long);
    write("lang/de/dilemmas/x.toml", "[[dilemma]]\nid = \"streik\"\n");
    let found = new(&before);
    for says in [
        "lang/fr: dilemma 'strike'",
        "no dilemma 'streik'",
        "no lang/de.toml",
    ] {
        assert!(found.iter().any(|i| i.contains(says)), "{says}: {found:#?}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
