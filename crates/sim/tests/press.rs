//! "The morning papers": two rival front pages on every decision.

use sim::content::Choice;
use sim::press::{self, Tone};
use sim::rotation::Aired;
use sim::validate::{Severity, validate};
use sim::{Content, Game};
use std::collections::BTreeMap;
use std::sync::Arc;

fn content() -> Arc<Content> {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content");
    Arc::new(Content::load_dir(dir).expect("content loads"))
}

/// Every headline of a game played by a seeded rotation.
fn headlines(content: &Arc<Content>, seed: u64) -> Vec<Vec<press::FrontPage>> {
    let mut g = Game::new(Arc::clone(content), seed);
    let mut i = seed as usize;
    let mut out = Vec::new();
    while !g.is_over() {
        if g.forming_government().is_some() {
            g.form_government(g.default_government()).unwrap();
            continue;
        }
        let opts = g.available_options();
        let pick = opts[i % opts.len()].0;
        out.push(g.choose(pick).unwrap().papers);
        i += 1;
    }
    out
}

#[test]
fn press_content_is_valid() {
    let c = content();
    assert_eq!(c.press.paper.len(), 2, "press.toml loads two papers");
    let errors: Vec<_> = validate(&c)
        .into_iter()
        .filter(|i| i.severity == Severity::Error && i.location.starts_with("press"))
        .collect();
    assert!(errors.is_empty(), "{errors:#?}");
}

#[test]
fn every_decision_makes_both_front_pages() {
    let c = content();
    for seed in [1, 3, 7] {
        let all = headlines(&c, seed);
        assert!(!all.is_empty());
        for papers in &all {
            assert_eq!(papers.len(), 2);
            for p in papers {
                assert!(!p.headline.contains('{'), "unfilled: {}", p.headline);
            }
        }
    }
}

#[test]
fn the_same_seed_prints_the_same_papers() {
    let c = content();
    assert_eq!(headlines(&c, 5), headlines(&c, 5));
}

#[test]
fn rival_papers_split_on_a_partisan_choice() {
    let c = content();
    let budget = c.dilemma("budget_review").expect("budget dilemma");
    let tax: &Choice = &budget.options[0];
    assert!(tax.lean <= -2);
    let pages = press::front_pages(
        &c.press,
        &[],
        &budget.title,
        tax,
        press::Mood::meter(50),
        1,
        &mut Aired::default(),
        &|r| r.is_empty(),
    );
    let tones: Vec<Tone> = pages.iter().map(|p| p.tone).collect();
    assert_eq!(tones, [Tone::Friendly, Tone::Harsh]);
    // The authored override wins over the templates.
    assert_eq!(pages[0].headline, tax.headline_left.clone().unwrap());
}

#[test]
fn a_hostile_press_shows_on_both_papers() {
    let c = content();
    let budget = c.dilemma("budget_review").expect("budget dilemma");
    let freeze = budget
        .options
        .iter()
        .find(|o| o.lean == 0)
        .expect("a centrist option");
    let warm = press::front_pages(
        &c.press,
        &[],
        &budget.title,
        freeze,
        press::Mood::meter(90),
        1,
        &mut Aired::default(),
        &|r| r.is_empty(),
    );
    let cold = press::front_pages(
        &c.press,
        &[],
        &budget.title,
        freeze,
        press::Mood::meter(5),
        1,
        &mut Aired::default(),
        &|r| r.is_empty(),
    );
    assert!(warm.iter().all(|p| p.tone == Tone::Friendly));
    assert!(cold.iter().all(|p| p.tone == Tone::Harsh));
}

#[test]
fn every_front_page_opens_an_article_in_its_own_voice() {
    let c = content();
    for seed in [1, 3, 7] {
        for papers in headlines(&c, seed) {
            for p in &papers {
                assert!(!p.opening.contains('{'), "unfilled: {}", p.opening);
                let sentences = p.opening.matches(['.', '!', '?']).count();
                assert!(sentences >= 2, "too short: {}", p.opening);
            }
            assert_ne!(papers[0].opening, papers[1].opening);
        }
    }
}

#[test]
fn an_opening_must_be_two_sentences() {
    let mut c = (*content()).clone();
    c.press.opening[0].text = "Just one sentence.".into();
    let errors: Vec<_> = validate(&c)
        .into_iter()
        .filter(|i| i.severity == Severity::Error && i.location == "press opening 1")
        .collect();
    assert_eq!(errors.len(), 1, "{errors:#?}");
}

/// Which `[[opening]]` a printed one came from.
fn opening_of(c: &Content, printed: &str) -> usize {
    c.press
        .opening
        .iter()
        .position(|t| {
            let fixed = t
                .text
                .split('{')
                .map(|s| s.split_once('}').map_or(s, |x| x.1));
            fixed.into_iter().all(|part| printed.contains(part))
        })
        .expect("a printed opening comes from press.toml")
}

#[test]
fn no_opening_comes_back_until_its_pool_runs_out() {
    let c = content();
    for seed in 0..60 {
        let mut heard: BTreeMap<(String, Tone, bool), Vec<usize>> = BTreeMap::new();
        for p in headlines(&c, seed).into_iter().flatten() {
            let i = opening_of(&c, &p.opening);
            let side = c.press.opening[i].side;
            let pool = c
                .press
                .opening
                .iter()
                .filter(|t| {
                    t.requires.is_empty()
                        && t.secret == c.press.opening[i].secret
                        && t.tone == p.tone
                        && t.side == side
                })
                .count();
            let heard = heard
                .entry((p.paper.clone(), p.tone, c.press.opening[i].secret))
                .or_default();
            let recent = heard.iter().rev().take(pool - 1);
            assert!(
                !recent.clone().any(|&x| x == i),
                "seed {seed}: {} ({:?}) ran opening {i} again after {heard:?}",
                p.paper,
                p.tone
            );
            heard.push(i);
        }
    }
}

/// Every secret option in the game, with its dilemma's title.
fn secrets(c: &Content) -> Vec<(&str, &Choice)> {
    c.dilemmas
        .iter()
        .flat_map(|d| d.options.iter().map(|o| (d.title.as_str(), o)))
        .filter(|(_, o)| o.secret)
        .collect()
}

#[test]
fn no_paper_names_a_secret_option() {
    let c = content();
    let all = secrets(&c);
    assert!(all.iter().any(|(_, o)| o.label == "Pay quietly"));
    for (title, o) in all {
        let label = press::as_headline(&o.label).to_lowercase();
        // However warm or hostile the press is, and whichever opening's turn
        // it is.
        for meter in [5, 50, 95] {
            for seed in 0..12 {
                let pages = press::front_pages(
                    &c.press,
                    &[("leader", "President"), ("country", "Calder")],
                    title,
                    o,
                    press::Mood::meter(meter),
                    seed,
                    &mut Aired::default(),
                    &|r| r.is_empty(),
                );
                assert_eq!(pages.len(), 2);
                assert_eq!(pages[0].headline, o.headline_left.clone().unwrap());
                assert_eq!(pages[1].headline, o.headline_right.clone().unwrap());
                for p in &pages {
                    assert_eq!(p.tone, Tone::Neutral);
                    assert!(c.press.opening[opening_of(&c, &p.opening)].secret);
                    let page = format!("{} {}", p.headline, p.opening).to_lowercase();
                    assert!(!page.contains(&label), "{title}: {page}");
                }
            }
        }
    }
}

#[test]
fn an_ordinary_option_never_gets_a_secret_opening() {
    let c = content();
    let budget = c.dilemma("budget_review").expect("budget dilemma");
    let mut aired = Aired::default();
    for _ in 0..40 {
        for p in press::front_pages(
            &c.press,
            &[],
            &budget.title,
            &budget.options[3],
            press::Mood::meter(50),
            1,
            &mut aired,
            &|r| r.is_empty(),
        ) {
            assert!(!c.press.opening[opening_of(&c, &p.opening)].secret);
        }
    }
}

#[test]
fn the_validator_guards_secret_options() {
    let errors = |c: &Content| -> Vec<String> {
        validate(c)
            .into_iter()
            .filter(|i| i.severity == Severity::Error)
            .map(|i| i.message)
            .collect()
    };
    let base = (*content()).clone();
    assert!(errors(&base).is_empty());
    let with = |edit: &dyn Fn(&mut Content)| {
        let mut c = base.clone();
        edit(&mut c);
        errors(&c).join("\n")
    };
    fn ransom(c: &mut Content) -> &mut Choice {
        let d = c.dilemmas.iter_mut().find(|d| d.id == "ransom_note");
        &mut d.expect("ransom note").options[0]
    }
    assert!(with(&|c| ransom(c).headline = None).contains("a secret option needs"));
    assert!(with(&|c| ransom(c).secret = false).contains("only for a secret option"));
    assert!(
        with(&|c| ransom(c).headline_left = Some("They chose to pay quietly".into()))
            .contains("names the secret option")
    );
    assert!(with(&|c| c.press.opening.retain(|t| !t.secret)).contains("no neutral secret opening"));
    assert!(
        with(&|c| {
            let t = c.press.opening.iter_mut().find(|t| t.secret).unwrap();
            t.text = "The government chose \"{choice}\". Nobody knows.".into();
        })
        .contains("can't name {choice}")
    );
    assert!(with(&|c| c.press.template[0].secret = true).contains("only a neutral opening"));
    assert!(
        with(&|c| {
            let l = &mut c.voices.line[0];
            l.dilemma = Some("ransom_note".into());
            l.choice = Some("Pay quietly".into());
        })
        .contains("the street can't have an opinion")
    );
}
