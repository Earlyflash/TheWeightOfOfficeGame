//! "The history books judge you": three accounts of a finished game.

use sim::legacy::{self, Fragment, Part, Voice};
use sim::validate::{Severity, validate};
use sim::{Content, Game};
use std::collections::BTreeSet;
use std::sync::Arc;

fn content() -> Arc<Content> {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content");
    Arc::new(Content::load_dir(dir).expect("content loads"))
}

/// Play to the end, picking options by a simple seeded rotation.
fn finished(content: &Arc<Content>, seed: u64) -> Game {
    let mut g = Game::new(Arc::clone(content), seed);
    let mut i = seed as usize;
    while !g.is_over() {
        if g.forming_government().is_some() {
            g.form_government(g.default_government()).unwrap();
            continue;
        }
        let opts = g.available_options();
        let pick = opts[i % opts.len()].0;
        g.choose(pick).unwrap();
        i += 1;
    }
    g
}

#[test]
fn history_content_is_valid() {
    let c = content();
    assert!(!c.history.fragment.is_empty(), "history.toml loads");
    let errors: Vec<_> = validate(&c)
        .into_iter()
        .filter(|i| i.severity == Severity::Error && i.location.starts_with("history"))
        .collect();
    assert!(errors.is_empty(), "{errors:#?}");
}

#[test]
fn scenarios_keep_the_history_books() {
    let c = content();
    for sc in &c.scenarios {
        let with = c.with_scenario(&sc.id).expect("scenario applies");
        assert_eq!(with.history.fragment.len(), c.history.fragment.len());
    }
}

#[test]
fn nothing_to_judge_mid_game() {
    let g = Game::new(content(), 1);
    assert!(legacy::legacy(&g).is_empty());
}

#[test]
fn three_distinct_accounts_for_every_finished_game() {
    let c = content();
    let mut openings = BTreeSet::new();
    let mut decisions = BTreeSet::new();
    for seed in 0..40 {
        let g = finished(&c, seed);
        let picked = legacy::fragments(&g);
        assert_eq!(picked.first().map(|f| f.part), Some(Part::Opening));
        assert_eq!(picked.last().map(|f| f.part), Some(Part::Verdict));
        openings.insert(picked[0].id.clone());
        decisions.extend(
            picked
                .iter()
                .filter(|f| f.part == Part::Decision)
                .map(|f| f.id.clone()),
        );

        let accounts = legacy::legacy(&g);
        assert_eq!(
            accounts.iter().map(|a| a.voice).collect::<Vec<_>>(),
            Voice::ALL.to_vec()
        );
        for a in &accounts {
            assert!(!a.title.is_empty());
            assert_eq!(a.paragraphs.len(), picked.len());
            assert!(
                a.paragraphs.iter().all(|p| !p.contains('{')),
                "unfilled placeholder: {:?}",
                a.paragraphs
            );
        }
        assert_ne!(accounts[0].paragraphs, accounts[1].paragraphs);
        assert_ne!(accounts[1].paragraphs, accounts[2].paragraphs);

        // Deterministic: the same game tells the same story.
        assert_eq!(legacy::legacy(&finished(&c, seed)), accounts);
    }
    assert!(openings.len() > 1, "only one kind of ending: {openings:?}");
    assert!(decisions.len() > 3, "too few decisions told: {decisions:?}");
}

#[test]
fn heaviest_decisions_first_and_capped() {
    let c = content();
    for seed in 0..20 {
        let g = finished(&c, seed);
        let weights: Vec<i32> = legacy::fragments(&g)
            .iter()
            .filter(|f| f.part == Part::Decision)
            .map(|f| f.weight)
            .collect();
        assert!(weights.len() <= legacy::MAX_DECISIONS);
        assert!(weights.windows(2).all(|w| w[0] >= w[1]), "{weights:?}");
    }
}

#[test]
fn validator_wants_an_opening_for_every_ending() {
    let mut c = (*content()).clone();
    c.history.fragment.retain(|f| f.id != "open_cabinet");
    let issues = validate(&c);
    assert!(
        issues
            .iter()
            .any(|i| i.severity == Severity::Error && i.message.contains("'cabinet_collapse'"))
    );
}

#[test]
fn validator_rejects_bad_fragments() {
    let mut c = (*content()).clone();
    let same = "Same words.".to_string();
    c.history.fragment.push(Fragment {
        id: "bad".into(),
        part: Part::Decision,
        weight: 1,
        endings: vec!["exploded".into()],
        requires: sim::content::Requirements {
            flags: vec!["never_set_anywhere".into()],
            ..Default::default()
        },
        biographer: same.clone(),
        opposition: same.clone(),
        textbook: "Different.".into(),
    });
    let msgs: Vec<String> = validate(&c)
        .into_iter()
        .filter(|i| i.severity == Severity::Error && i.location.contains("'bad'"))
        .map(|i| i.message)
        .collect();
    assert!(msgs.iter().any(|m| m.contains("differently")), "{msgs:?}");
    assert!(
        msgs.iter().any(|m| m.contains("unknown ending")),
        "{msgs:?}"
    );
    assert!(
        msgs.iter().any(|m| m.contains("never_set_anywhere")),
        "{msgs:?}"
    );
}
