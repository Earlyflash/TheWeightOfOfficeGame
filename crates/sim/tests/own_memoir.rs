//! Your own memoirs (#627): the chapters match the history books, and the
//! reviews answer them from the record.

use sim::legacy::{self, Part};
use sim::own_memoir::{Finding, MAX_CHAPTERS, Telling, chapters, publish};
use sim::validate::{Severity, validate};
use sim::{Content, Game};
use std::sync::Arc;

fn content() -> Arc<Content> {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content");
    Arc::new(Content::load_dir(dir).expect("content loads"))
}

fn finished(content: &Arc<Content>, seed: u64) -> Game {
    let mut g = Game::new(Arc::clone(content), seed);
    let mut i = seed as usize;
    while !g.is_over() {
        if g.forming_government().is_some() {
            g.form_government(g.default_government()).unwrap();
            continue;
        }
        let opts = g.available_options();
        g.choose(opts[i % opts.len()].0).unwrap();
        i += 1;
    }
    g
}

/// Whether a review of `finding`'s kind, in any wording, is in `text`.
fn says(c: &Content, text: &str, finding: Finding, paper: &str, minister: &str) -> bool {
    let of = c.own_memoir.review.iter().filter(|r| r.finding == finding);
    of.flat_map(|r| [&r.biographer, &r.opposition, &r.textbook])
        .map(|line| c.leader_text(line, true))
        .map(|line| {
            line.replace("{paper}", paper)
                .replace("{minister}", minister)
        })
        .any(|line| text.contains(&line))
}

#[test]
fn chapters_are_the_history_books_decisions() {
    let c = content();
    let mut full = 0;
    for seed in 0..60 {
        let g = finished(&c, seed);
        let books: Vec<&str> = (legacy::fragments(&g).into_iter())
            .filter(|f| f.part == Part::Decision)
            .map(|f| f.id.as_str())
            .collect();
        let mine = chapters(&g);
        assert!(mine.len() <= MAX_CHAPTERS);
        full += usize::from(mine.len() == MAX_CHAPTERS);
        // In the books' order, one each, and about something you decided.
        let places: Vec<usize> = (mine.iter())
            .map(|ch| books.iter().position(|b| *b == ch.fragment).unwrap())
            .collect();
        assert!(places.is_sorted_by(|a, b| a < b), "seed {seed}");
        for ch in &mine {
            assert!(!ch.origin.deputy && g.state.history.contains(&ch.origin));
            let d = c.dilemma(&ch.origin.dilemma).unwrap();
            let picked = d.options.iter().find(|o| o.label == ch.origin.choice);
            // Everyone named spoke on the option you took.
            assert!(ch.table.len() <= picked.unwrap().advice.len());
        }
    }
    assert!(full > 30, "only {full} of 60 games fill a book");
}

#[test]
fn blaming_a_minister_who_warned_you_is_always_caught_out() {
    let c = content();
    let (mut warners, mut backers) = (0, 0);
    for seed in 0..60 {
        let g = finished(&c, seed);
        let mine = chapters(&g);
        for (n, ch) in mine.iter().enumerate() {
            for w in &ch.table {
                // Whatever the other chapters say.
                for rest in [Telling::Stand, Telling::Own] {
                    let mut told = vec![rest; mine.len()];
                    told[n] = Telling::Blame(w.name.clone());
                    let book = publish(&g, &told).unwrap();
                    let all: Vec<&str> = book.reviews.iter().map(|r| r.text.as_str()).collect();
                    let all = all.join("\n");
                    let said = |f| says(&c, &all, f, &ch.origin.title, &w.name);
                    assert_eq!(said(Finding::BlamedWarner), w.warned, "{all}");
                    assert_eq!(said(Finding::BlamedBacker), !w.warned, "{all}");
                }
                *(if w.warned { &mut warners } else { &mut backers }) += 1;
            }
        }
    }
    assert!(warners > 20 && backers > 20, "{warners} {backers}");
}

#[test]
fn the_record_decides_between_pride_and_regret() {
    let c = content();
    let (mut harmed, mut fine) = (0, 0);
    for seed in 0..60 {
        for ch in chapters(&finished(&c, seed)) {
            let (stand, own) = (
                ch.finding(&Telling::Stand).unwrap(),
                ch.finding(&Telling::Own).unwrap(),
            );
            assert_eq!(stand.backed(), !ch.harmed);
            assert_eq!(own.backed(), ch.harmed);
            assert_eq!(ch.finding(&Telling::Blame("Nobody".into())), None);
            *(if ch.harmed { &mut harmed } else { &mut fine }) += 1;
        }
    }
    assert!(harmed > 20 && fine > 20, "{harmed} harmed, {fine} fine");
}

#[test]
fn the_same_book_gets_the_same_reviews_and_changes_nothing() {
    let c = content();
    for seed in 0..20 {
        let (a, b) = (finished(&c, seed), finished(&c, seed));
        let before = serde_json::to_string(&a.state).unwrap();
        let told = vec![Telling::Stand; chapters(&a).len()];
        let book = publish(&a, &told);
        assert_eq!(book, publish(&b, &told));
        assert_eq!(serde_json::to_string(&a.state).unwrap(), before);
        let Some(book) = book else { continue };
        assert_eq!(book.reviews.len(), 3);
        let all: String = book.reviews.iter().map(|r| r.text.as_str()).collect();
        assert!(!all.contains(['{', '}']), "{all}");
        assert!(book.reviews[2].text.ends_with(&book.line));
        assert!(c.own_memoir.titles.stand.contains(&book.title));
        // One telling too few is not a book.
        assert_eq!(publish(&a, &told[1..]), None);
    }
}

#[test]
fn a_short_career_gets_fewer_chapters_and_a_quiet_one_none() {
    let c = content();
    let mut g = (0..60)
        .map(|s| finished(&c, s))
        .find(|g| chapters(g).len() == MAX_CHAPTERS)
        .unwrap();
    let all = chapters(&g);
    // Only the first of them taken: a shorter book, still reviewed in full.
    g.state.history.retain(|o| *o == all[0].origin);
    g.state.heard.clear();
    assert_eq!(chapters(&g).len(), 1);
    assert!(chapters(&g)[0].table.is_empty(), "an older save");
    assert_eq!(publish(&g, &[Telling::Own]).unwrap().reviews.len(), 3);
    // None of it yours: nothing to write.
    g.state.history[0].deputy = true;
    assert!(chapters(&g).is_empty());
    assert_eq!(publish(&g, &[]), None);
    // Nor while the game goes on.
    assert!(chapters(&Game::new(Arc::clone(&c), 1)).is_empty());
}

#[test]
fn the_validator_wants_every_finding_answered() {
    let errors = |c: &Content| -> Vec<String> {
        (validate(c).into_iter())
            .filter(|i| i.severity == Severity::Error && i.location == "own_memoir")
            .map(|i| i.message)
            .collect()
    };
    let mut c = (*content()).clone();
    assert_eq!(errors(&c), Vec::<String>::new());
    c.own_memoir
        .review
        .retain(|r| r.finding != Finding::OwnedWrongly);
    c.own_memoir.review[0].textbook = "Nothing about {papers}.".into();
    c.own_memoir.titles.mixed.clear();
    let found = errors(&c).join("\n");
    for want in [
        "no review for OwnedWrongly",
        "has to say {paper}",
        "unknown placeholder",
        "titles mixed",
    ] {
        assert!(found.contains(want), "{want}: {found}");
    }
}

#[test]
fn the_decision_an_inquiry_asked_about_gets_a_chapter_that_says_so() {
    use sim::inquiry::{Finding as Oath, InquiryRun};
    let c = content();
    let lines = &c.own_memoir.oath;
    for (found, line) in [
        (Oath::Candid, &lines.candid),
        (Oath::Evasive, &lines.evasive),
        (Oath::Misled, &lines.misled),
    ] {
        let mut g = finished(&c, 3);
        assert!(chapters(&g).iter().all(|ch| ch.oath.is_none()));
        let about = (g.state.history.iter().find(|o| !o.deputy))
            .unwrap()
            .clone();
        // Nothing else to tell, so the book has room for it.
        g.state.flags = [found.flag().to_string()].into();
        g.state.inquiry = Some(InquiryRun {
            turn: 14,
            decision: 0,
            origin: about.clone(),
            minister: String::new(),
            holds: [None; 3],
            witness: Default::default(),
            counsel: None,
            given: Vec::new(),
            due: 16,
            finding: Some(found),
        });
        let mine = chapters(&g);
        let asked = mine
            .iter()
            .find(|ch| ch.origin == about)
            .expect("a chapter");
        assert_eq!(asked.oath, Some(found));
        assert!(mine.iter().filter(|ch| ch.oath.is_some()).count() == 1);
        for told in [Telling::Stand, Telling::Own] {
            assert!(asked.passage(&c, &told).ends_with(line.as_str()));
        }
    }
}
